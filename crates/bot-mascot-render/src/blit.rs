use tiny_skia::{PixmapMut, Transform};

/// Bilinear, pad-edged, source-over blit of a square premultiplied RGBA image under an affine
/// transform, matching tiny-skia's `draw_pixmap` (non-AA rect, pixel-centre sampling).
#[cfg(test)]
pub(crate) fn blit_bilinear(dst: &mut PixmapMut<'_>, src: &[u8], size: u32, tf: Transform) {
    blit_bilinear_rect(dst, src, size, [0, 0, size, size], tf, false);
}

#[inline(always)]
fn unpack_rgba_u64(p: u32) -> u64 {
    // Lane layout (16 bits each): [ A | G | B | R ] -> max 255 * 256 = 65280 <= 65535 (no carry).
    (p as u64 & 0x00ff_00ff) | (((p >> 8) as u64 & 0x00ff_00ff) << 32)
}

#[inline(always)]
fn pack_rgba_u64(sum: u64) -> u32 {
    let rb = (sum >> 8) & 0x00ff_00ff;
    let ga = (sum >> 40) & 0x00ff_00ff;
    (rb | (ga << 8)) as u32
}

#[inline(always)]
fn blend_over(dst: u32, src: u32) -> u32 {
    let sa = src >> 24;
    if sa >= 255 || (dst >> 24) == 0 {
        return src;
    }
    let keep = 255 - sa;
    let sr = src & 0xff;
    let sg = (src >> 8) & 0xff;
    let sb = (src >> 16) & 0xff;
    let dr = (sr + (((dst & 0xff) * keep + 127) / 255)).min(255);
    let dg = (sg + ((((dst >> 8) & 0xff) * keep + 127) / 255)).min(255);
    let db = (sb + ((((dst >> 16) & 0xff) * keep + 127) / 255)).min(255);
    let da = (sa + (((dst >> 24) * keep + 127) / 255)).min(255);
    dr | (dg << 8) | (db << 16) | (da << 24)
}

#[inline(always)]
fn bilerp_u32(pa: u32, pb: u32, pc: u32, pd: u32, fx: i64, fy: i64) -> u32 {
    if pa == pb && pa == pc && pa == pd {
        return pa;
    }
    // 4-bit fractional weights in [0, 16]; sum of the 4 weights is 256.
    let tx = (((fx & 0xffff) + 2048) >> 12) as u64;
    let ty = (((fy & 0xffff) + 2048) >> 12) as u64;
    let itx = 16 - tx;
    let ity = 16 - ty;
    let wa = itx * ity;
    let wb = tx * ity;
    let wc = itx * ty;
    let wd = tx * ty;
    let sum = unpack_rgba_u64(pa) * wa
        + unpack_rgba_u64(pb) * wb
        + unpack_rgba_u64(pc) * wc
        + unpack_rgba_u64(pd) * wd
        + 0x0080_0080_0080_0080;
    pack_rgba_u64(sum)
}

/// Bilinear blit restricted to a non-transparent source sub-rect `[sx0, sy0, sx1, sy1]` (in
/// source pixels). When `dst_empty` is true, destination pixels are known to be transparent so
/// source-over blending is skipped.
pub(crate) fn blit_bilinear_rect(
    dst: &mut PixmapMut<'_>,
    src: &[u8],
    size: u32,
    src_rect: [u32; 4],
    tf: Transform,
    dst_empty: bool,
) {
    let n = size as usize;
    if n == 0 || src.len() < n * n * 4 {
        return;
    }
    let rx0 = src_rect[0].min(size);
    let ry0 = src_rect[1].min(size);
    let rx1 = src_rect[2].min(size);
    let ry1 = src_rect[3].min(size);
    if rx0 >= rx1 || ry0 >= ry1 {
        return;
    }
    let Some(inv) = tf.invert() else {
        return;
    };
    let (dw, dh) = (dst.width() as i64, dst.height() as i64);
    let f_rx0 = rx0.saturating_sub(1) as f32;
    let f_ry0 = ry0.saturating_sub(1) as f32;
    let f_rx1 = (rx1 + 1).min(size) as f32;
    let f_ry1 = (ry1 + 1).min(size) as f32;

    let corners = [
        (f_rx0, f_ry0),
        (f_rx1, f_ry0),
        (f_rx0, f_ry1),
        (f_rx1, f_ry1),
    ]
    .map(|(x, y)| (tf.sx * x + tf.kx * y + tf.tx, tf.ky * x + tf.sy * y + tf.ty));
    let min_x = corners.iter().map(|c| c.0).fold(f32::INFINITY, f32::min);
    let max_x = corners.iter().map(|c| c.0).fold(f32::NEG_INFINITY, f32::max);
    let min_y = corners.iter().map(|c| c.1).fold(f32::INFINITY, f32::min);
    let max_y = corners.iter().map(|c| c.1).fold(f32::NEG_INFINITY, f32::max);
    if !(min_x.is_finite() && max_x.is_finite() && min_y.is_finite() && max_y.is_finite()) {
        return;
    }
    let x0 = (min_x.floor() as i64).clamp(0, dw);
    let x1 = (max_x.ceil() as i64).clamp(0, dw);
    let y0 = (min_y.floor() as i64).clamp(0, dh);
    let y1 = (max_y.ceil() as i64).clamp(0, dh);
    if x0 >= x1 || y0 >= y1 {
        return;
    }

    // Fast path when both buffers are 4-byte aligned (always true for Vec<u8>/Pixmap).
    if let (Ok(src_u32), Ok(dst_u32)) = (
        bytemuck::try_cast_slice::<u8, u32>(&src[..n * n * 4]),
        bytemuck::try_cast_slice_mut::<u8, u32>(dst.data_mut()),
    ) {
        if dst_empty {
            blit_u32_impl::<true>(dst_u32, dw as usize, src_u32, n, inv, x0, x1, y0, y1);
        } else {
            blit_u32_impl::<false>(dst_u32, dw as usize, src_u32, n, inv, x0, x1, y0, y1);
        }
        return;
    }

    // Unaligned fallback (never hit in practice on Pixmap/Vec<u8>).
    let max_i = n as i32 - 1;
    let stride = dw as usize * 4;
    let out = dst.data_mut();
    let du_fp = (inv.sx * 65536.0) as i64;
    let dv_fp = (inv.ky * 65536.0) as i64;
    let s_fp = (n as i64) << 16;
    let half_fp: i64 = 1 << 15;
    for py in y0..y1 {
        let cy = py as f32 + 0.5;
        let cx = x0 as f32 + 0.5;
        let mut u_fp = ((inv.sx * cx + inv.kx * cy + inv.tx) * 65536.0) as i64;
        let mut v_fp = ((inv.ky * cx + inv.sy * cy + inv.ty) * 65536.0) as i64;
        let row = &mut out[py as usize * stride..(py as usize + 1) * stride];
        let mut o = x0 as usize * 4;
        for _ in x0..x1 {
            if (u_fp as u64) < (s_fp as u64) && (v_fp as u64) < (s_fp as u64) {
                let fx = u_fp - half_fp;
                let fy = v_fp - half_fp;
                let ix = (fx >> 16) as i32;
                let iy = (fy >> 16) as i32;
                let xa = ix.clamp(0, max_i) as usize;
                let xb = (ix + 1).clamp(0, max_i) as usize;
                let ya = iy.clamp(0, max_i) as usize * n;
                let yb = (iy + 1).clamp(0, max_i) as usize * n;
                let load = |idx: usize| {
                    let k = idx * 4;
                    u32::from_le_bytes([src[k], src[k + 1], src[k + 2], src[k + 3]])
                };
                let (pa, pb, pc, pd) = (load(ya + xa), load(ya + xb), load(yb + xa), load(yb + xb));
                if ((pa | pb | pc | pd) & 0xff00_0000) != 0 {
                    let s_px = bilerp_u32(pa, pb, pc, pd, fx, fy);
                    let res = if dst_empty {
                        s_px
                    } else {
                        let d_px = u32::from_le_bytes([row[o], row[o + 1], row[o + 2], row[o + 3]]);
                        blend_over(d_px, s_px)
                    };
                    row[o..o + 4].copy_from_slice(&res.to_le_bytes());
                }
            }
            u_fp += du_fp;
            v_fp += dv_fp;
            o += 4;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn blit_u32_impl<const DST_EMPTY: bool>(
    dst: &mut [u32],
    dw: usize,
    src: &[u32],
    n: usize,
    inv: Transform,
    x0: i64,
    x1: i64,
    y0: i64,
    y1: i64,
) {
    let max_i = n as i32 - 1;
    let inner_max = (n as u32).saturating_sub(1);
    let du_fp = (inv.sx * 65536.0) as i64;
    let dv_fp = (inv.ky * 65536.0) as i64;
    let s_fp = (n as u64) << 16;
    let half_fp: i64 = 1 << 15;
    let count = (x1 - x0) as usize;
    let x0_u = x0 as usize;

    for py in y0..y1 {
        let cy = py as f32 + 0.5;
        let cx = x0 as f32 + 0.5;
        let mut u_fp = ((inv.sx * cx + inv.kx * cy + inv.tx) * 65536.0) as i64;
        let mut v_fp = ((inv.ky * cx + inv.sy * cy + inv.ty) * 65536.0) as i64;
        let row = &mut dst[py as usize * dw + x0_u..py as usize * dw + x0_u + count];
        for dp in row.iter_mut() {
            if (u_fp as u64) < s_fp && (v_fp as u64) < s_fp {
                let fx = u_fp - half_fp;
                let fy = v_fp - half_fp;
                let ix = (fx >> 16) as i32;
                let iy = (fy >> 16) as i32;
                let (pa, pb, pc, pd) = if (ix as u32) < inner_max && (iy as u32) < inner_max {
                    let row0 = iy as usize * n + ix as usize;
                    let row1 = row0 + n;
                    // SAFETY: ix < n - 1 and iy < n - 1, and src.len() == n * n.
                    unsafe {
                        (
                            *src.get_unchecked(row0),
                            *src.get_unchecked(row0 + 1),
                            *src.get_unchecked(row1),
                            *src.get_unchecked(row1 + 1),
                        )
                    }
                } else {
                    let xa = ix.clamp(0, max_i) as usize;
                    let xb = (ix + 1).clamp(0, max_i) as usize;
                    let ya = iy.clamp(0, max_i) as usize * n;
                    let yb = (iy + 1).clamp(0, max_i) as usize * n;
                    (src[ya + xa], src[ya + xb], src[yb + xa], src[yb + xb])
                };
                if ((pa | pb | pc | pd) & 0xff00_0000) != 0 {
                    let s_px = bilerp_u32(pa, pb, pc, pd, fx, fy);
                    if DST_EMPTY {
                        *dp = s_px;
                    } else {
                        *dp = blend_over(*dp, s_px);
                    }
                }
            }
            u_fp += du_fp;
            v_fp += dv_fp;
        }
    }
}

/// Computes the tight non-transparent bounding box `[x0, y0, x1, y1]` of a square RGBA8 sprite.
pub(crate) fn alpha_bounds(rgba: &[u8], size: u32) -> [u32; 4] {
    let n = size as usize;
    if n == 0 || rgba.len() < n * n * 4 {
        return [0, 0, 0, 0];
    }
    let mut min_x = n;
    let mut min_y = n;
    let mut max_x = 0usize;
    let mut max_y = 0usize;
    if let Ok(pixels) = bytemuck::try_cast_slice::<u8, u32>(&rgba[..n * n * 4]) {
        for y in 0..n {
            let row = &pixels[y * n..(y + 1) * n];
            for (x, &p) in row.iter().enumerate() {
                if (p & 0xff00_0000) != 0 {
                    min_x = min_x.min(x);
                    max_x = max_x.max(x + 1);
                    min_y = min_y.min(y);
                    max_y = max_y.max(y + 1);
                }
            }
        }
    } else {
        for y in 0..n {
            let row = &rgba[y * n * 4..(y + 1) * n * 4];
            for x in 0..n {
                if row[x * 4 + 3] != 0 {
                    min_x = min_x.min(x);
                    max_x = max_x.max(x + 1);
                    min_y = min_y.min(y);
                    max_y = max_y.max(y + 1);
                }
            }
        }
    }
    if min_x >= max_x || min_y >= max_y {
        [0, 0, 0, 0]
    } else {
        [min_x as u32, min_y as u32, max_x as u32, max_y as u32]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, PixmapRef};

    fn sample_src(n: u32) -> Vec<u8> {
        let mut v = vec![0u8; (n * n * 4) as usize];
        let c = n as f32 / 2.0;
        for y in 0..n {
            for x in 0..n {
                let d = ((x as f32 - c).hypot(y as f32 - c) / c).min(1.0);
                let a = ((1.0 - d) * 1.6).min(1.0);
                let i = ((y * n + x) * 4) as usize;
                let a8 = (a * 255.0).round();
                v[i] = (a8 * (x as f32 / n as f32)).round() as u8;
                v[i + 1] = (a8 * 0.5).round() as u8;
                v[i + 2] = (a8 * (y as f32 / n as f32)).round() as u8;
                v[i + 3] = a8 as u8;
            }
        }
        v
    }

    #[test]
    fn matches_tiny_skia_draw_pixmap() {
        let n = 97;
        let src = sample_src(n);
        let tfs = [
            Transform::from_row(1.0, 0.0, 0.0, 1.0, 10.3, 7.8),
            Transform::from_row(2.31, 0.0, 0.0, 2.31, -12.0, 4.4),
            Transform::from_row(0.6, 0.0, 0.0, 0.6, 40.0, 33.0),
            Transform::from_row(1.9, 0.21, -0.21, 1.9, 30.0, -8.0),
        ];
        for tf in tfs {
            let mut reference = Pixmap::new(200, 200).unwrap();
            reference.fill(tiny_skia::Color::from_rgba8(30, 60, 90, 128));
            let mut ours = reference.clone();
            reference.draw_pixmap(
                0,
                0,
                PixmapRef::from_bytes(&src, n, n).unwrap(),
                &PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() },
                tf,
                None,
            );
            blit_bilinear(&mut ours.as_mut(), &src, n, tf);
            let mut worst = 0;
            let mut off = 0;
            for (a, b) in reference.data().chunks_exact(4).zip(ours.data().chunks_exact(4)) {
                let d = a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap();
                worst = worst.max(d);
                if d > 2 {
                    off += 1;
                }
            }
            // Only rect-edge pixels may disagree (sub-pixel inclusion rule).
            assert!(worst <= 3 && off <= n as usize * 2, "{tf:?}: {off} pixels differ by >2 (worst {worst})");
        }
    }
}
