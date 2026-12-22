// WGSL port of Open Bot Avatar's dom/metal/shaders.ts (open-bot-avatar#39): ray-marched brushed metal
// over the shared 3D SDF. Header (uniforms, SDF sampling, normals, socket distance, softbox) matches glass.wgsl.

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
        if (e.z > 0.0 && p.z <= e.w + 5.0 && max(abs(delta.x), abs(delta.y)) < e.z * 0.49) {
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


fn fresnel_metal(cos_theta: f32, f0: vec3<f32>) -> vec3<f32> {
    let x = clamp(1.0 - cos_theta, 0.0, 1.0);
    let x2 = x * x;
    let x5 = x2 * x2 * x;
    let schlick = f0 + (vec3<f32>(1.0) - f0) * x5;
    let f82_dip = (cos_theta * x5) / 0.067;
    let edge_darken = mix(vec3<f32>(0.18), vec3<f32>(0.08), f0);
    return max(schlick - edge_darken * f82_dip * f0, f0 * 0.12);
}

fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 = p3 + dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn value_noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let w = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash12(i + vec2<f32>(0.0, 0.0)), hash12(i + vec2<f32>(1.0, 0.0)), w.x),
        mix(hash12(i + vec2<f32>(0.0, 1.0)), hash12(i + vec2<f32>(1.0, 1.0)), w.x),
        w.y,
    );
}

fn brush_grain(p: vec3<f32>) -> f32 {
    let q = p - u.pivot_bottomy.xyz;
    let horiz = q.x * 0.055 + q.z * 0.055;
    let g1 = value_noise2(vec2<f32>(horiz, q.y * 4.80));
    let g2 = value_noise2(vec2<f32>(horiz * 2.1 + 17.1, q.y * 10.50));
    return (g1 * 0.62 + g2 * 0.38) - 0.5;
}

fn sample_metal_env(dir_s: vec3<f32>, r: f32) -> vec3<f32> {
    let d = normalize(dir_s);
    let h = -d.y - 0.18 * d.x;
    let blur = mix(0.045, 0.38, r);

    let dark_flag = vec3<f32>(0.028, 0.032, 0.042);
    let floor_bounce = vec3<f32>(0.24, 0.25, 0.28);
    let horizon_glow = vec3<f32>(0.56, 0.58, 0.64);
    let upper_vault = vec3<f32>(0.20, 0.22, 0.27);

    let floor_band = smoothstep(-0.88, -0.26, h) * (1.0 - smoothstep(-0.22, 0.04, h));
    let dark_band = smoothstep(-0.20, 0.02, h) * (1.0 - smoothstep(0.10, 0.38, h));
    let sky_band = smoothstep(0.06, 0.62, h);

    var col = mix(floor_bounce, upper_vault, sky_band);
    col = mix(col, horizon_glow, floor_band * mix(0.76, 0.40, r));
    col = mix(col, dark_flag, dark_band * mix(0.92, 0.56, r));

    let gain = mix(1.0, 0.34, r);

    let key_front = softbox(d, vec3<f32>(-0.44, -0.54, 0.72), vec2<f32>(0.46, 0.20), 0.11 + blur * 0.62, -0.48);
    let key_top = softbox(d, vec3<f32>(-0.46, -0.78, -0.42), vec2<f32>(0.68, 0.17), 0.09 + blur * 0.52, -0.32);
    let right_fill = softbox(d, vec3<f32>(0.58, -0.46, 0.67), vec2<f32>(0.20, 0.40), 0.12 + blur * 0.58, 0.36);
    let left_strip = softbox(d, vec3<f32>(-0.92, -0.06, 0.38), vec2<f32>(0.13, 0.62), 0.09 + blur * 0.44, 0.08);
    let right_rim = softbox(d, vec3<f32>(0.88, -0.10, -0.46), vec2<f32>(0.17, 0.68), 0.10 + blur * 0.48, -0.06);
    let left_rim = softbox(d, vec3<f32>(-0.88, 0.08, -0.46), vec2<f32>(0.15, 0.58), 0.10 + blur * 0.48, 0.10);
    let low_kick = softbox(d, vec3<f32>(0.38, 0.72, 0.58), vec2<f32>(0.54, 0.16), 0.20 + blur * 0.72, 0.24);
    let crown_rim = softbox(d, vec3<f32>(0.06, -0.92, -0.38), vec2<f32>(0.64, 0.13), 0.10 + blur * 0.52, 0.06);

    let warm = vec3<f32>(1.03, 1.00, 0.96);
    let cool = vec3<f32>(0.94, 0.98, 1.05);
    col = col + warm * (key_front * 2.75 + key_top * 2.95 + low_kick * 0.75) * gain;
    col = col + cool * (right_fill * 1.50 + left_strip * 2.25 + right_rim * 2.45 + left_rim * 2.05 + crown_rim * 2.25) * gain;

    let front_soft = pow(max(0.0, dot(d, normalize(vec3<f32>(-0.26, -0.38, 0.89)))), mix(4.6, 1.9, r));
    col = col + warm * front_soft * mix(0.20, 0.42, r);
    return col;
}

fn shade_metal_surface(n_s: vec3<f32>, rd_s: vec3<f32>, f0: vec3<f32>, brush: f32, brush_fade: f32, ao: f32) -> vec3<f32> {
    let cos1 = clamp(dot(-rd_s, n_s), 0.0, 1.0);
    let f = fresnel_metal(cos1, f0);
    let refl_s = reflect(rd_s, n_s);

    let up_ref = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(n_s.y) < 0.92);
    let tangent_x = normalize(cross(up_ref, n_s));
    let bitangent_y = cross(n_s, tangent_x);

    let aniso = 0.080 * (1.0 - 0.18 * brush * brush_fade);
    let refl_up = normalize(refl_s + bitangent_y * aniso);
    let refl_dn = normalize(refl_s - bitangent_y * aniso);

    let r_satin = clamp(0.42 + 0.06 * brush * brush_fade, 0.34, 0.56);
    let satin_env = 0.50 * sample_metal_env(refl_s, r_satin)
        + 0.25 * sample_metal_env(refl_up, r_satin)
        + 0.25 * sample_metal_env(refl_dn, r_satin);

    let r_polish = clamp(0.075 + 0.03 * brush * brush_fade, 0.05, 0.14);
    let polish_env = sample_metal_env(refl_s, r_polish);

    let polish_mix = mix(0.42, 0.66, pow(1.0 - cos1, 1.7));
    let env = mix(satin_env, polish_env, polish_mix);

    let multi_scatter = 0.095 * (0.45 + 0.55 * clamp(-n_s.y * 0.5 + 0.5, 0.0, 1.0));
    var col = f * env * (0.98 + 0.045 * brush * brush_fade) + f0 * f0 * multi_scatter;

    let spec_ao = mix(ao, ao * ao, 0.38);
    col = col * mix(spec_ao, 1.0, pow(1.0 - cos1, 3.0) * 0.35);

    let rim = pow(1.0 - cos1, 3.4);
    col = col + mix(f0, vec3<f32>(0.92, 0.96, 1.0), 0.40) * (rim * 0.25 * ao);
    return col;
}

fn metal_f0_of(srgb: vec3<f32>) -> vec3<f32> {
    let max_c = max(srgb.r, max(srgb.g, srgb.b));
    let min_c = min(srgb.r, min(srgb.g, srgb.b));
    let sat = select(0.0, (max_c - min_c) / max_c, max_c > 0.001);

    let lin = pow(clamp(srgb, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.65));

    let neutral_tint = vec3<f32>(0.95, 0.98, 1.03);
    let neutral_refl = mix(0.22, 0.87, smoothstep(0.0, 0.92, pow(max_c, 1.35)));
    let neutral_metal = neutral_tint * neutral_refl;

    let pure_lin = select(vec3<f32>(1.0), lin / max(max(lin.r, max(lin.g, lin.b)), 0.001), max_c > 0.02);
    let alloy_hue = mix(pure_lin, vec3<f32>(1.0), 0.02);
    let chrom_refl = mix(0.44, 0.94, smoothstep(0.05, 0.85, max_c));
    var chrom_metal = alloy_hue * chrom_refl;

    let warm_gold = smoothstep(0.35, 0.85, srgb.r) * smoothstep(0.25, 0.70, srgb.g) * (1.0 - smoothstep(0.25, 0.55, srgb.b));
    chrom_metal = chrom_metal * mix(1.0, 1.06, warm_gold);

    let sat_mix = smoothstep(0.04, 0.24, sat);
    return clamp(mix(neutral_metal, chrom_metal, sat_mix), vec3<f32>(0.015), vec3<f32>(0.96));
}

fn calc_ao(p: vec3<f32>, n: vec3<f32>) -> f32 {
    if (u.voxel_pix_cap.w > 0.5) {
        return 1.0;
    }
    var ao = 1.0;
    var w = 0.62;
    for (var i: i32 = 1; i <= 4; i = i + 1) {
        let fi = f32(i);
        let dist = 0.52 * fi + 0.24 * fi * fi;
        let d = map_sdf(p + n * dist);
        ao = ao - clamp((dist - d) / dist, 0.0, 1.0) * w;
        w = w * 0.54;
    }
    return clamp(ao, 0.28, 1.0);
}

fn trace_ray(
    screen_xy: vec2<f32>,
    view: mat3x3<f32>,
    inv_view: mat3x3<f32>,
    body_f0: vec3<f32>,
    brush_fade: f32,
) -> vec4<f32> {
    let radius = u.box_min_radius.w;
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

    for (var i: i32 = 0; i < 88; i = i + 1) {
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
        t = t + max(d * 0.80, 0.06);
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
    let ao = calc_ao(p1, n1);
    let paint = surface_paint(p1);
    var f0 = body_f0;
    if (paint.a > 0.002) {
        // Bare metal is never dark; a dark feature is blackened, or nose and mouth would not read.
        let c = paint.rgb / paint.a;
        let blackened = mix(0.16, 1.0, smoothstep(0.05, 0.50, max(c.r, max(c.g, c.b))));
        f0 = mix(body_f0, metal_f0_of(c) * blackened, paint.a);
    }

    let brush = brush_grain(p1);
    var n_metal = n1;
    if (brush_fade > 0.001) {
        let b_up = brush_grain(p1 + vec3<f32>(0.0, 0.08, 0.0));
        let slope = (b_up - brush) * 0.075 * brush_fade;
        n_metal = normalize(n1 + vec3<f32>(0.0, slope, 0.0));
    }

    var eye_mask = 0.0;
    var eye_color = vec3<f32>(0.0);
    var socket_ao = 1.0;
    if (!is_capsule) {
        let sock = socket_distance(p1, n1);
        let d_eye = sock.d;
        let local = sock.local;
        if (d_eye < 2.2) {
            let texel = 1.0 / vec2<f32>(textureDimensions(eye_field, 0));
            let grad = vec2<f32>(
                textureSampleLevel(eye_field, linear_sampler, sock.uv + vec2<f32>(texel.x, 0.0), 0.0).r
                    - textureSampleLevel(eye_field, linear_sampler, sock.uv - vec2<f32>(texel.x, 0.0), 0.0).r,
                textureSampleLevel(eye_field, linear_sampler, sock.uv + vec2<f32>(0.0, texel.y), 0.0).r
                    - textureSampleLevel(eye_field, linear_sampler, sock.uv - vec2<f32>(0.0, texel.y), 0.0).r,
            );
            let g_len = length(grad);
            let outward = select(vec2<f32>(0.0, 1.0), grad / g_len, g_len > 1e-4);

            let chamfer_width = mix(0.80, 1.25, local.z);
            let bezel_band = smoothstep(chamfer_width, 0.12, d_eye) * smoothstep(-0.08, 0.24, d_eye);
            let chamfer_slope = mix(0.36, 0.56, local.z);
            n_metal = normalize(n_metal - vec3<f32>(outward * bezel_band * chamfer_slope, 0.0));

            socket_ao = 1.0 - 0.62 * (1.0 - smoothstep(-0.05, 0.40, d_eye));

            if (d_eye < 0.35) {
                let curve = clamp(local.xy * 0.90, vec2<f32>(-0.96), vec2<f32>(0.96));
                let dome = normalize(vec3<f32>(curve, sqrt(max(0.04, 1.0 - dot(curve, curve)))));
                let bead_n = normalize(view * dome);
                let bead_refl = reflect(rd_s, bead_n);
                let bead_key = softbox(bead_refl, vec3<f32>(-0.48, -0.64, 0.60), vec2<f32>(0.24, 0.30), 0.10, -0.35);
                let bead_fill = softbox(bead_refl, vec3<f32>(0.62, 0.42, 0.66), vec2<f32>(0.28, 0.22), 0.16, 0.30);
                let bead_rim = pow(1.0 - clamp(bead_n.z, 0.0, 1.0), 2.4);
                let ink_lin = pow(clamp(ink, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2));
                eye_color = ink_lin * (0.26 + 0.54 * clamp(bead_n.z, 0.0, 1.0))
                    + vec3<f32>(1.0, 0.99, 0.97) * (bead_key * 1.55)
                    + mix(f0, vec3<f32>(1.0), 0.45) * (bead_fill * 0.38 + bead_rim * 0.22);
                let aa = max(0.10, pixel_size * 1.15);
                eye_mask = 1.0 - smoothstep(-aa * 0.5, aa * 0.5, d_eye);
            }
        }
    }

    let n1_s = normalize(view * n_metal);
    var col = shade_metal_surface(n1_s, rd_s, f0, brush, brush_fade, ao * socket_ao);

    // One-bounce self-reflection on concave multi-part geometry.
    if (!is_capsule && eye_mask < 0.98) {
        let refl_m = normalize(reflect(rd, n_metal));
        if (dot(refl_m, n1) > 0.12) {
            let r_origin = p1 + n1 * 0.45;
            if (map_sdf(r_origin) > 0.08) {
                var s = 0.55;
                var s_prev = 0.0;
                var self_hit = false;
                for (var i: i32 = 0; i < 20; i = i + 1) {
                    let d = map_sdf(r_origin + refl_m * s);
                    if (d <= 0.0) {
                        self_hit = true;
                        break;
                    }
                    s_prev = s;
                    s = s + max(d * 0.85, 0.25);
                    if (s > radius * 1.35) {
                        break;
                    }
                }
                if (self_hit) {
                    var r_lo = s_prev;
                    var r_hi = s;
                    for (var k: i32 = 0; k < 4; k = k + 1) {
                        let mid = 0.5 * (r_lo + r_hi);
                        if (map_sdf(r_origin + refl_m * mid) <= 0.0) {
                            r_hi = mid;
                        } else {
                            r_lo = mid;
                        }
                    }
                    let p2 = r_origin + refl_m * r_hi;
                    let n2_s = normalize(view * calc_normal_stride(p2, 1.25));
                    let refl2_s = reflect(normalize(view * refl_m), n2_s);
                    let bounce_env = sample_metal_env(refl2_s, 0.42);
                    let cos1 = clamp(dot(-rd_s, n1_s), 0.0, 1.0);
                    let f1 = fresnel_metal(cos1, f0);
                    let bounce_col = f1 * f0 * bounce_env * 0.80;
                    let blend = smoothstep(0.6, 3.0, r_hi) * smoothstep(radius * 1.30, 3.5, r_hi) * 0.62;
                    col = mix(col, bounce_col, blend);
                }
            }
        }
    }

    let peak = max(col.r, max(col.g, col.b));
    if (peak > 0.0001) {
        var mapped = (peak * (1.0 + 0.18 * peak)) / (1.0 + 0.72 * peak);
        mapped = clamp(mapped, 0.0, 1.0);
        col = col * (mapped / peak);
        let white_roll = smoothstep(1.55, 3.60, peak);
        col = mix(col, vec3<f32>(mapped), white_roll * 0.55);
    }

    if (eye_mask > 0.001) {
        let e_peak = max(eye_color.r, max(eye_color.g, eye_color.b));
        let e_mapped = select(
            vec3<f32>(0.0),
            eye_color * ((e_peak / (1.0 + e_peak * 0.42)) / e_peak),
            e_peak > 0.0001,
        );
        col = mix(col, e_mapped, eye_mask);
    }

    col = pow(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
    return vec4<f32>(col, 1.0);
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
    let f0 = metal_f0_of(color);
    let brush_fade = smoothstep(0.95, 0.25, pixel_size);

    let probe_pos = pivot + inv_view * vec3<f32>(screen_xy, 0.0);
    let edge_dist = abs(map_sdf(probe_pos));

    if (pixel_size < 0.85 && edge_dist < max(4.5, pixel_size * 4.0)) {
        let o1 = vec2<f32>(0.375, 0.125) * pixel_size;
        let o2 = vec2<f32>(-0.125, 0.375) * pixel_size;
        let o3 = vec2<f32>(-0.375, -0.125) * pixel_size;
        let o4 = vec2<f32>(0.125, -0.375) * pixel_size;
        return 0.25 * (
            trace_ray(screen_xy + o1, view, inv_view, f0, brush_fade)
            + trace_ray(screen_xy + o2, view, inv_view, f0, brush_fade)
            + trace_ray(screen_xy + o3, view, inv_view, f0, brush_fade)
            + trace_ray(screen_xy + o4, view, inv_view, f0, brush_fade)
        );
    }
    return trace_ray(screen_xy, view, inv_view, f0, brush_fade);
}
