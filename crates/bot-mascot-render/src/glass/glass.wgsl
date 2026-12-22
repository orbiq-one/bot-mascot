// WGSL 1:1 port of Open Bot Avatar's dom/glass/shaders.ts.

struct Uniforms {
    view_col0: vec4<f32>,
    view_col1: vec4<f32>,
    view_col2: vec4<f32>,
    box_min_radius: vec4<f32>,    // xyz = boxMin, w = radius
    box_span_halfd: vec4<f32>,    // xyz = boxSpan, w = halfDepth
    pivot_bottomy: vec4<f32>,     // xyz = pivot, w = bottomY
    voxel_pix_cap: vec4<f32>,     // xy = voxelStep, z = pixelSize, w = isCapsule (0.0 or 1.0)
    capsule_dims: vec4<f32>,      // xy = capsuleDims, z = paint map mip level (-1 = no paint), w = field spans both sides (0.0 or 1.0)
    color_pad: vec4<f32>,         // xyz = color
    ink_pad: vec4<f32>,           // xyz = ink
    eye_region0: vec4<f32>,
    eye_region1: vec4<f32>,
    eye_size: vec4<f32>,          // xy = eye0, zw = eye1
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var volume_field: texture_3d<f32>;
@group(0) @binding(2) var eye_field: texture_2d<f32>;
@group(0) @binding(3) var linear_sampler: sampler;
@group(0) @binding(4) var paint_tex: texture_2d<f32>;

const FAR: f32 = 3.8;
const IOR: f32 = 1.50;
const F0: f32 = 0.04;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) v_ndc: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let p = pos[vid];
    var out: VsOut;
    out.clip_pos = vec4<f32>(p, 0.0, 1.0);
    out.v_ndc = p;
    return out;
}

fn map_sdf(p: vec3<f32>) -> f32 {
    if (u.voxel_pix_cap.w > 0.5) {
        var q = p - u.pivot_bottomy.xyz;
        q.y = q.y - clamp(q.y, -u.capsule_dims.y, u.capsule_dims.y);
        return length(q) - u.capsule_dims.x;
    }
    let q = vec3<f32>(p.x, p.y, select(abs(p.z), p.z, u.capsule_dims.w > 0.5));
    let box_min = u.box_min_radius.xyz;
    let box_span = u.box_span_halfd.xyz;
    let box_max = box_min + box_span;
    let cl = clamp(q, box_min, box_max);
    let out_dist = length(q - cl);

    let tex_size = vec3<f32>(textureDimensions(volume_field, 0));
    let norm = (cl - box_min) / box_span;
    let uvw = (norm * (tex_size - 1.0) + 0.5) / tex_size;
    let sd_inside_pos = textureSampleLevel(volume_field, linear_sampler, uvw, 0.0).r;

    if (out_dist > 0.0001) {
        return max(-sd_inside_pos, 0.0) + out_dist;
    }
    return -sd_inside_pos;
}

// Features and mouth, projected along z (premultiplied sRGB): the map's left half onto the front,
// its right half, which has only the parts colored as a whole, onto the back.
fn surface_paint(p: vec3<f32>) -> vec4<f32> {
    if (u.capsule_dims.z < 0.0) {
        return vec4<f32>(0.0);
    }
    let uv = vec2<f32>(clamp(p.x, 1.0, 99.0) / 200.0, p.y / 100.0);
    let front = textureSampleLevel(paint_tex, linear_sampler, uv, u.capsule_dims.z);
    let back = textureSampleLevel(paint_tex, linear_sampler, uv + vec2<f32>(0.5, 0.0), u.capsule_dims.z);
    return mix(back, front, smoothstep(0.0, 0.6, p.z));
}

fn calc_normal_stride(p: vec3<f32>, mult: f32) -> vec3<f32> {
    if (u.voxel_pix_cap.w > 0.5) {
        let e = 0.12;
        return normalize(vec3<f32>(
            map_sdf(p + vec3<f32>(e, 0.0, 0.0)) - map_sdf(p - vec3<f32>(e, 0.0, 0.0)),
            map_sdf(p + vec3<f32>(0.0, e, 0.0)) - map_sdf(p - vec3<f32>(0.0, e, 0.0)),
            map_sdf(p + vec3<f32>(0.0, 0.0, e)) - map_sdf(p - vec3<f32>(0.0, 0.0, e)),
        ));
    }
    let hx = u.voxel_pix_cap.x * mult;
    let hz = u.voxel_pix_cap.y * mult;
    let g = vec3<f32>(
        (map_sdf(p + vec3<f32>(hx, 0.0, 0.0)) - map_sdf(p - vec3<f32>(hx, 0.0, 0.0))) / hx,
        (map_sdf(p + vec3<f32>(0.0, hx, 0.0)) - map_sdf(p - vec3<f32>(0.0, hx, 0.0))) / hx,
        (map_sdf(p + vec3<f32>(0.0, 0.0, hz)) - map_sdf(p - vec3<f32>(0.0, 0.0, hz))) / hz,
    );
    let len = length(g);
    return select(vec3<f32>(0.0, 0.0, 1.0), g / len, len > 1e-5);
}

fn calc_normal(p: vec3<f32>) -> vec3<f32> {
    return calc_normal_stride(p, 0.90);
}

struct SocketResult {
    d: f32,
    uv: vec2<f32>,
    local: vec3<f32>,
};

fn socket_distance(p: vec3<f32>, normal: vec3<f32>) -> SocketResult {
    var res = SocketResult(FAR, vec2<f32>(0.0), vec3<f32>(0.0));
    if (normal.z < 0.05 || p.z < 0.0) {
        return res;
    }
    for (var i: i32 = 0; i < 2; i = i + 1) {
        let e = select(u.eye_region1, u.eye_region0, i == 0);
        let es = select(u.eye_size.zw, u.eye_size.xy, i == 0);
        let delta = p.xy - e.xy;
        if (e.z > 0.0 && p.z <= e.w + 2.5 && max(abs(delta.x), abs(delta.y)) < e.z * 0.49) {
            let coords = delta / e.z;
            let sample_uv = (coords + 0.5 + vec2<f32>(f32(i), 0.0)) * vec2<f32>(0.5, 1.0);
            let d = (textureSampleLevel(eye_field, linear_sampler, sample_uv, 0.0).r - 0.5) * 7.6;
            if (d >= 3.6) {
                continue;
            }
            res.uv = sample_uv;
            let lxy = 2.0 * delta / max(es, vec2<f32>(0.01));
            let lz = smoothstep(0.35, 1.5, es.y / max(0.01, es.x));
            res.local = vec3<f32>(lxy, lz);
            res.d = d;
            return res;
        }
    }
    return res;
}

fn softbox(dir: vec3<f32>, center: vec3<f32>, half_size: vec2<f32>, softness: f32, tilt: f32) -> f32 {
    let c = normalize(center);
    let f = dot(dir, c);
    if (f <= 0.05) {
        return 0.0;
    }
    let up = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, -1.0, 0.0), abs(c.y) < 0.92);
    let ux = normalize(cross(up, c));
    let vx = cross(c, ux);
    var proj = vec2<f32>(dot(dir, ux), dot(dir, vx)) / max(f, 0.25);
    let ct = cos(tilt);
    let st = sin(tilt);
    proj = mat2x2<f32>(ct, -st, st, ct) * proj;
    let q = abs(proj) - half_size;
    let dist = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0);
    return 1.0 - smoothstep(-softness, softness, dist);
}

fn fresnel_schlick(cos_theta: f32) -> f32 {
    return F0 + (1.0 - F0) * pow(clamp(1.0 - cos_theta, 0.0, 1.0), 5.0);
}

fn sample_outer_studio(dir_s: vec3<f32>, jewel_tint: vec3<f32>) -> vec3<f32> {
    let d = normalize(dir_s);
    let up_fade = smoothstep(0.9, -0.9, d.y);
    let base_room = mix(vec3<f32>(0.020), jewel_tint * 0.14, 0.42) * (0.65 + 0.55 * up_fade);
    let floor_bounce = pow(clamp(d.y, 0.0, 1.0), 2.2);
    var col = base_room + jewel_tint * (0.42 * floor_bounce);

    let key_main = softbox(d, vec3<f32>(-0.60, -0.74, -0.30), vec2<f32>(0.70, 0.155), 0.090, -0.52);
    let key_rim = softbox(d, vec3<f32>(-0.24, -0.76, -0.60), vec2<f32>(0.70, 0.095), 0.075, -0.22);
    let left_shoulder = softbox(d, vec3<f32>(-0.94, -0.06, -0.32), vec2<f32>(0.105, 0.28), 0.078, 0.05);
    let left_hip = softbox(d, vec3<f32>(-0.88, 0.42, -0.24), vec2<f32>(0.095, 0.18), 0.085, -0.18);
    let right_dome = softbox(d, vec3<f32>(0.56, -0.70, -0.44), vec2<f32>(0.46, 0.085), 0.080, 0.42);
    let right_strip = softbox(d, vec3<f32>(0.84, -0.18, -0.50), vec2<f32>(0.095, 0.52), 0.080, 0.14);

    let side_glow = pow(clamp(1.0 - abs(d.z), 0.0, 1.0), 1.8) * (0.55 + 0.45 * smoothstep(0.6, -0.7, d.y));
    col = col + vec3<f32>(1.0) * (
        key_main * 13.0 + key_rim * 8.0 + left_shoulder * 7.0
        + left_hip * 4.5 + right_dome * 7.2 + right_strip * 7.8
    );
    col = col + mix(jewel_tint, vec3<f32>(0.95, 1.0, 1.0), 0.48) * (side_glow * 1.15);
    return col;
}

fn sample_internal_studio(pos_s: vec3<f32>, dir_s: vec3<f32>, jewel_tint: vec3<f32>, is_tir: f32) -> vec3<f32> {
    let d = normalize(dir_s);
    let radius = u.box_min_radius.w;
    let pivot = u.pivot_bottomy.xyz;
    let bottom_y = u.pivot_bottomy.w;

    let up_fade = smoothstep(1.0, -1.0, d.y);
    var col = mix(vec3<f32>(0.022), jewel_tint * 0.22, 0.55) * (0.65 + 0.50 * up_fade);

    let floor_rel_y = (bottom_y - pivot.y) + 2.8;
    if (d.y > -0.05) {
        let dy_safe = max(d.y, 0.08);
        let t_floor = clamp((floor_rel_y - pos_s.y) / dy_safe, 0.0, 260.0);
        let fp = pos_s + d * t_floor;
        let r2 = dot(fp.xz, fp.xz) / (radius * radius * 0.60);
        let caustic_pool = exp(-r2 * 0.85);
        let hot_core = exp(-r2 * 2.4);
        let floor_fade = smoothstep(-0.05, 0.42, d.y);
        col = col + jewel_tint * (1.05 * caustic_pool + 0.48 * hot_core) * floor_fade;
    }

    let upper_left = pow(max(0.0, dot(d, normalize(vec3<f32>(-0.55, -0.72, -0.42)))), 3.2);
    let right_rim = pow(max(0.0, dot(d, normalize(vec3<f32>(0.82, -0.25, -0.52)))), 3.6);
    let left_rim = pow(max(0.0, dot(d, normalize(vec3<f32>(-0.88, 0.12, -0.46)))), 3.4);
    let top_glow = pow(max(0.0, dot(d, normalize(vec3<f32>(0.05, -0.92, -0.38)))), 3.0);

    let tir_boost = mix(0.92, 1.22, is_tir);
    col = col + mix(jewel_tint, vec3<f32>(1.0), 0.52)
        * (upper_left * 1.45 + right_rim * 1.15 + left_rim * 1.05 + top_glow * 1.10)
        * tir_boost;
    return col;
}

fn trace_ray(
    screen_xy: vec2<f32>,
    view: mat3x3<f32>,
    inv_view: mat3x3<f32>,
    jewel_tint: vec3<f32>,
    absorb_sigma: vec3<f32>,
) -> vec4<f32> {
    let radius = u.box_min_radius.w;
    let half_depth = u.box_span_halfd.w;
    let pivot = u.pivot_bottomy.xyz;
    let pixel_size = u.voxel_pix_cap.z;
    let is_capsule = u.voxel_pix_cap.w > 0.5;
    let ink = u.ink_pad.xyz;

    let rd_s = vec3<f32>(0.0, 0.0, -1.0);
    let ro_s = vec3<f32>(screen_xy, radius * 1.25);
    let ro = pivot + inv_view * ro_s;
    let rd = inv_view * rd_s;

    let oc = ro - pivot;
    let b = dot(oc, rd);
    let c = dot(oc, oc) - radius * radius;
    let disc = b * b - c;
    if (disc < 0.0) {
        return vec4<f32>(0.0);
    }

    let t_min = max(0.0, -b - sqrt(disc));
    let t_max = -b + sqrt(disc);
    var t = t_min;
    var t_prev = t_min;
    var hit = false;

    for (var i: i32 = 0; i < 64; i = i + 1) {
        let d = map_sdf(ro + rd * t);
        if (d <= 0.004) {
            if (d <= 0.0) {
                hit = true;
                break;
            }
            let t_probe = min(t_max, t + 0.06);
            if (map_sdf(ro + rd * t_probe) <= 0.0) {
                t_prev = t;
                t = t_probe;
                hit = true;
                break;
            }
        }
        t_prev = t;
        t = t + max(d * 0.82, 0.08);
        if (t > t_max) {
            break;
        }
    }
    if (!hit) {
        return vec4<f32>(0.0);
    }

    var lo = t_prev;
    var hi = t;
    for (var i: i32 = 0; i < 6; i = i + 1) {
        let mid = 0.5 * (lo + hi);
        if (map_sdf(ro + rd * mid) <= 0.0) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    t = hi;

    let p1 = ro + rd * t;
    let n1 = calc_normal(p1);
    let n1_s = normalize(view * n1);
    let p1_s = view * (p1 - pivot);
    let cos1 = clamp(dot(-rd, n1), 0.0, 1.0);
    let f1 = fresnel_schlick(cos1);

    var eye_mask = 0.0;
    var eye_color = vec3<f32>(0.0);
    var eye_bezel = 0.0;
    if (!is_capsule) {
        let sock = socket_distance(p1, n1);
        let d_eye = sock.d;
        let local = sock.local;
        if (d_eye < 1.8) {
            let lip = smoothstep(0.95, 0.04, d_eye) * smoothstep(-0.06, 0.18, d_eye);
            let lower_right = smoothstep(-0.25, 0.85, local.y * 0.80 + local.x * 0.45);
            eye_bezel = lip * lower_right;

            if (d_eye < 0.35) {
                let curve = clamp(local.xy * 0.90, vec2<f32>(-0.96), vec2<f32>(0.96));
                let dome = normalize(vec3<f32>(curve, sqrt(max(0.04, 1.0 - dot(curve, curve)))));
                let bead_n = normalize(view * dome);
                let bead_refl = reflect(rd_s, bead_n);
                let bead_spec = softbox(bead_refl, vec3<f32>(-0.52, -0.68, 0.52), vec2<f32>(0.22, 0.28), 0.10, -0.35);
                eye_color = ink * 0.12 + vec3<f32>(1.0) * (bead_spec * 1.45);
                let aa = max(0.10, pixel_size * 1.2);
                eye_mask = 1.0 - smoothstep(-aa * 0.5, aa * 0.5, d_eye);
            }
        }
    }

    let refl_dir_s = reflect(rd_s, n1_s);
    let ext_refl = sample_outer_studio(refl_dir_s, jewel_tint);
    var accum = ext_refl * f1;

    let ray_pos = p1 - n1 * 0.05;
    var ray_dir = refract(rd, n1, 1.0 / IOR);
    let weight = 1.0 - f1;
    var direct_trans = 0.0;
    var tir_energy = 0.0;

    if (length(ray_dir) < 0.001) {
        ray_dir = reflect(rd, n1);
        accum = accum + sample_outer_studio(view * ray_dir, jewel_tint) * weight;
    } else {
        ray_dir = normalize(ray_dir);
        let p_start = ray_pos + ray_dir * 0.05;

        if (map_sdf(p_start) > 0.0) {
            let exit_dir_s = normalize(view * ray_dir);
            let env_out = sample_internal_studio(p1_s, exit_dir_s, jewel_tint, 0.0);
            accum = accum + env_out * weight;
            direct_trans = weight * smoothstep(0.10, -0.70, exit_dir_s.z);
        } else {
            var s = 0.0;
            var s_prev = 0.0;
            let max_dist = max(half_depth * 4.5, radius * 2.4);
            var exited = false;

            for (var step_idx: i32 = 0; step_idx < 64; step_idx = step_idx + 1) {
                let q = p_start + ray_dir * s;
                let d = map_sdf(q);
                if (d > 0.0) {
                    exited = true;
                    break;
                }
                s_prev = s;
                s = s + max(-d * 0.82, 0.12);
                if (s > max_dist) {
                    break;
                }
            }

            if (exited) {
                var blo = s_prev;
                var bhi = s;
                for (var b_step: i32 = 0; b_step < 5; b_step = b_step + 1) {
                    let mid = 0.5 * (blo + bhi);
                    if (map_sdf(p_start + ray_dir * mid) > 0.0) {
                        bhi = mid;
                    } else {
                        blo = mid;
                    }
                }
                s = bhi;
            }

            let total_path = s + 0.06;
            let p_exit = p_start + ray_dir * s;
            let p_exit_s = view * (p_exit - pivot);

            let ref_scale = max(half_depth * 2.2, 14.0);
            let optical_dist = total_path / (ref_scale + total_path * 0.30);
            let beer = exp(-absorb_sigma * optical_dist);

            if (!exited) {
                let exit_dir_s = normalize(view * ray_dir);
                accum = accum + sample_internal_studio(p_exit_s, exit_dir_s, jewel_tint, 0.0) * beer * weight;
                direct_trans = weight * smoothstep(0.10, -0.70, exit_dir_s.z);
            } else {
                let n_out = calc_normal_stride(p_exit, 1.15);
                let n_in = -n_out;
                let refl_dir = normalize(reflect(ray_dir, n_in));
                let refl_env = sample_internal_studio(p_exit_s, view * refl_dir, jewel_tint, 1.0);
                let beer_tir = exp(-absorb_sigma * (optical_dist * 1.22));

                var exit_dir = refract(ray_dir, n_in, IOR);
                if (length(exit_dir) < 0.001) {
                    tir_energy = weight * 0.65;
                    accum = accum + refl_env * beer_tir * weight;
                } else {
                    exit_dir = normalize(exit_dir);
                    let cos_trans = clamp(dot(exit_dir, n_out), 0.0, 1.0);
                    let f_exit = fresnel_schlick(cos_trans);

                    let exit_dir_s = normalize(view * exit_dir);
                    let env_out = sample_internal_studio(p_exit_s, exit_dir_s, jewel_tint, 0.0);
                    let exit_weight = weight * (1.0 - f_exit);
                    let refl_weight = weight * f_exit;

                    accum = accum + env_out * beer * exit_weight + refl_env * beer_tir * refl_weight;
                    direct_trans = exit_weight * smoothstep(0.10, -0.70, exit_dir_s.z);
                    tir_energy = refl_weight * 0.65;
                }
            }
        }
    }

    accum = accum + mix(jewel_tint, vec3<f32>(1.0), 0.55) * (eye_bezel * 1.05);

    let peak = max(accum.r, max(accum.g, accum.b));
    var col = accum;
    if (peak > 0.0001) {
        let mapped = peak / (1.0 + peak * 0.48);
        col = accum * (mapped / peak);
        let white_roll = smoothstep(2.2, 5.2, peak);
        col = mix(col, vec3<f32>(mapped), white_roll * 0.80);
    }

    let lum = max(col.r, max(col.g, col.b));
    let edge_transparency = mix(0.36, 0.68, pow(1.0 - cos1, 1.55));
    var alpha = clamp(
        edge_transparency
            - 0.12 * clamp(direct_trans, 0.0, 1.0)
            + 0.52 * smoothstep(0.16, 0.90, lum)
            + 0.16 * clamp(tir_energy, 0.0, 1.0),
        0.28,
        0.98,
    );

    // Features are enamel on the glass: opaque and softly lit, under the same reflections.
    let paint = surface_paint(p1);
    if (paint.a > 0.002) {
        let lit = 0.62 + 0.38 * clamp(dot(n1_s, normalize(vec3<f32>(-0.40, -0.65, 0.65))), 0.0, 1.0);
        let enamel = pow(paint.rgb / paint.a, vec3<f32>(2.2)) * lit;
        col = mix(col, enamel + min(ext_refl * f1, vec3<f32>(0.6)), paint.a);
        alpha = mix(alpha, 1.0, paint.a);
    }

    if (eye_mask > 0.001) {
        let e_peak = max(eye_color.r, max(eye_color.g, eye_color.b));
        let e_mapped = select(
            vec3<f32>(0.0),
            eye_color * ((e_peak / (1.0 + e_peak * 0.4)) / e_peak),
            e_peak > 0.0001,
        );
        col = mix(col, e_mapped, eye_mask);
        alpha = mix(alpha, 1.0, eye_mask);
    }

    col = pow(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
    return vec4<f32>(col * alpha, alpha);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let view = mat3x3<f32>(u.view_col0.xyz, u.view_col1.xyz, u.view_col2.xyz);
    let inv_view = transpose(view);
    let radius = u.box_min_radius.w;
    let pivot = u.pivot_bottomy.xyz;
    let pixel_size = u.voxel_pix_cap.z;
    let color = u.color_pad.xyz;

    let screen_xy = vec2<f32>(in.v_ndc.x, -in.v_ndc.y) * radius;

    let max_c = max(color.r, max(color.g, color.b));
    let min_c = min(color.r, min(color.g, color.b));
    let sat = select(0.0, (max_c - min_c) / max_c, max_c > 0.001);
    let pure_hue = select(vec3<f32>(0.88, 0.94, 0.97), color / max_c, max_c > 0.05);
    let jewel_tint = mix(vec3<f32>(0.88, 0.94, 0.97), pure_hue, clamp(sat * 1.08, 0.0, 1.0));
    let trans_color = mix(vec3<f32>(0.97), jewel_tint, clamp(sat * 0.88, 0.0, 1.0));
    let absorb_sigma = -log(max(trans_color, vec3<f32>(0.12))) * 0.62 + vec3<f32>(0.08);

    let probe_pos = pivot + inv_view * vec3<f32>(screen_xy, 0.0);
    let edge_dist = abs(map_sdf(probe_pos));

    if (pixel_size < 0.85 && edge_dist < max(2.2, pixel_size * 3.0)) {
        let o1 = vec2<f32>(0.375, 0.125) * pixel_size;
        let o2 = vec2<f32>(-0.125, 0.375) * pixel_size;
        let o3 = vec2<f32>(-0.375, -0.125) * pixel_size;
        let o4 = vec2<f32>(0.125, -0.375) * pixel_size;
        return 0.25 * (
            trace_ray(screen_xy + o1, view, inv_view, jewel_tint, absorb_sigma)
            + trace_ray(screen_xy + o2, view, inv_view, jewel_tint, absorb_sigma)
            + trace_ray(screen_xy + o3, view, inv_view, jewel_tint, absorb_sigma)
            + trace_ray(screen_xy + o4, view, inv_view, jewel_tint, absorb_sigma)
        );
    }
    return trace_ray(screen_xy, view, inv_view, jewel_tint, absorb_sigma);
}
