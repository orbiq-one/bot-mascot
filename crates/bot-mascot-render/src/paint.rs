//! The paint map: a v2 definition's features and mouth, drawn once from the front, which the 3D
//! materials project onto the body along z.

use crate::flat::paint_loops_on_pixmap;
use bot_mascot_core::SurfacePaint;
use tiny_skia::{Pixmap, Transform};

/// Edge in pixels of each half: the front on the left, the back on the right, both as seen from the
/// front and covering the `0 0 100 100` viewBox.
pub const PAINT_SIZE: u32 = 512;
const MIPS: u32 = (2 * PAINT_SIZE).ilog2() + 1;

/// Premultiplied RGBA8, `2 * PAINT_SIZE` wide, row-major from the top.
pub fn paint_map(paint: &SurfacePaint) -> Vec<u8> {
    let mut pixmap = Pixmap::new(2 * PAINT_SIZE, PAINT_SIZE).expect("valid pixmap size");
    let scale = PAINT_SIZE as f32 / 100.0;
    for (layers, x) in [(&paint.layers, 0.0), (&paint.back, PAINT_SIZE as f32)] {
        let tf = Transform::from_scale(scale, scale).post_translate(x, 0.0);
        for (fill, loops) in layers {
            paint_loops_on_pixmap(&mut pixmap, loops, fill, tf);
        }
    }
    pixmap.take()
}

/// Mip level of the paint map for a render at `units` viewBox units per pixel.
pub(crate) fn paint_lod(units: f64) -> f32 {
    (units * PAINT_SIZE as f64 / 100.0).log2().max(0.0) as f32
}

pub(crate) struct PaintTexture {
    tex: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
    uploaded: String,
}

impl PaintTexture {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("paint_map"),
            size: wgpu::Extent3d {
                width: 2 * PAINT_SIZE,
                height: PAINT_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: MIPS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        Self { tex, view, uploaded: String::new() }
    }

    pub(crate) fn layout_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
        wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        }
    }

    pub(crate) fn upload(&mut self, queue: &wgpu::Queue, paint: &SurfacePaint) {
        if self.uploaded == paint.key {
            return;
        }
        let mut data = paint_map(paint);
        let (mut width, mut height) = (2 * PAINT_SIZE, PAINT_SIZE);
        for level in 0..MIPS {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.tex,
                    mip_level: level,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * width),
                    rows_per_image: Some(height),
                },
                wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            );
            if level + 1 < MIPS {
                (data, width, height) =
                    crate::fluffy::renderer::downsample_rgba_2d(&data, width, height);
            }
        }
        self.uploaded.clone_from(&paint.key);
    }
}
