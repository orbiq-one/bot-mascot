// WGSL 1:1 port of Open Bot Avatar's dom/fluffy/shaders.ts.

struct Uniforms {
    view_col0: vec4<f32>,
    view_col1: vec4<f32>,
    view_col2: vec4<f32>,
    pivot_radius: vec4<f32>,    // xyz = pivot, w = radius
    extent_shell: vec4<f32>,    // xyz = extent, w = shell
    color_strand: vec4<f32>,    // xyz = color, w = strandWidth
    ink_flags: vec4<f32>,       // xyz = ink, w = paint map mip level (-1 = no paint)
    eye_region0: vec4<f32>,
    eye_region1: vec4<f32>,
    eye_size: vec4<f32>,        // xy = eye0 size, zw = eye1 size
    mouth: vec4<f32>,           // xy = middle of the corners, z = half width (0 = no mouth), w = sag of the upper lip
    mouth_open: vec4<f32>,      // x = opening below it, y = lip radius
    pass_info: vec4<u32>,       // x = pass (0 body, 1 shell, 2 strand), y = fewerReads (0/1), z = finish (0 fluffy, 1 matte)
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var pile_tex: texture_2d<f32>;
@group(0) @binding(2) var repeat_sampler: sampler;
@group(0) @binding(3) var eye_field: texture_2d<f32>;
@group(0) @binding(4) var clamp_sampler: sampler;
@group(0) @binding(5) var brushed_pile: texture_3d<f32>;
@group(0) @binding(6) var dye_ramp: texture_2d<f32>;
@group(0) @binding(7) var paint_tex: texture_2d<f32>;

const BODY: u32 = 0u;
const SHELL: u32 = 1u;
const STRAND: u32 = 2u;
const FAR: f32 = 3.8;
const DYE_RAMP_RANGE: f32 = 2.4;
const FINISH_MATTE: u32 = 1u;

// Matte: the body with no pile, lit like clay. `d` is the distance to the nearer eye's contour.
fn matte_surface(color: vec3<f32>, n: vec3<f32>, light: vec3<f32>, d: f32) -> vec3<f32> {
    // Light wraps far round the body, and nothing shines.
    let wrap = clamp((dot(n, light) + 0.8) / 1.8, 0.0, 1.0);
    let sky = 0.5 - 0.5 * n.y;
    var lit = color * (0.66 + 0.40 * wrap * wrap + 0.05 * sky);
    // Shadows keep their hue: darker, not greyer.
    lit = mix(lit * lit, lit, 0.55 + 0.45 * wrap);
    // The socket around each eye sits a little deeper.
    return lit * (1.0 - 0.22 * (1.0 - smoothstep(-0.1, 1.7, d)));
}

// Features and mouth, projected along z (premultiplied sRGB): the map's left half onto the front,
// its right half, which has only the parts colored as a whole, onto the back.
fn surface_paint(p: vec3<f32>) -> vec4<f32> {
    if (u.ink_flags.w < 0.0) {
        return vec4<f32>(0.0);
    }
    let uv = vec2<f32>(clamp(p.x, 1.0, 99.0) / 200.0, p.y / 100.0);
    let front = textureSampleLevel(paint_tex, clamp_sampler, uv, u.ink_flags.w);
    let back = textureSampleLevel(paint_tex, clamp_sampler, uv + vec2<f32>(0.5, 0.0), u.ink_flags.w);
    return mix(back, front, smoothstep(0.0, 0.6, p.z));
}

// Roughly how far a point on the front is from the mouth's edge, viewBox units.
fn mouth_distance(p: vec3<f32>) -> f32 {
    if (u.mouth.z <= 0.0 || p.z <= 0.0) {
        return FAR;
    }
    let q = p.xy - u.mouth.xy;
    let t = clamp(q.x / u.mouth.z, -1.0, 1.0);
    let upper = u.mouth.w * (1.0 - t * t);
    let lower = upper + u.mouth_open.x * (1.0 - t * t * t * t);
    let dy = max(max(upper - q.y, q.y - lower), 0.0);
    let dx = max(abs(q.x) - u.mouth.z, 0.0);
    return length(vec2<f32>(dx, dy)) - u.mouth_open.y;
}

struct SocketResult {
    d: f32,
    uv: vec2<f32>,
    local: vec3<f32>,
};

fn socket_distance(p: vec3<f32>, normal: vec3<f32>) -> SocketResult {
    var res = SocketResult(FAR, vec2<f32>(0.0), vec3<f32>(0.0));
    if (normal.z < 0.03 || p.z < -0.05) {
        return res;
    }
    for (var i: i32 = 0; i < 2; i = i + 1) {
        let e = select(u.eye_region1, u.eye_region0, i == 0);
        let es = select(u.eye_size.zw, u.eye_size.xy, i == 0);
        let delta = p.xy - e.xy;
        if (e.z > 0.0 && p.z <= e.w && max(abs(delta.x), abs(delta.y)) < e.z * 0.49) {
            let coords = delta / e.z;
            let sample_uv = (coords + 0.5 + vec2<f32>(f32(i), 0.0)) * vec2<f32>(0.5, 1.0);
            let d = (textureSampleLevel(eye_field, clamp_sampler, sample_uv, 0.0).r - 0.5) * 7.6;
            if (d >= 3.77) {
                continue;
            }
            res.uv = sample_uv;
            let lxy = 2.0 * delta / max(es, vec2<f32>(0.01));
            let lz = smoothstep(0.35, 1.5, es.y / max(0.01, es.x));
            res.local = vec3<f32>(lxy, lz);
            res.d = d * mix(1.5, 1.0, lz);
            return res;
        }
    }
    return res;
}

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) p: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) v: vec3<f32>,
    @location(3) pile_position: vec3<f32>,
    @location(4) lean: vec3<f32>,
    @location(5) tip: f32,
    @location(6) variation: f32,
    @location(7) across: f32,
    @location(8) pocket_depth: f32,
    @location(9) root: vec3<f32>,
};

fn compute_vs(position: vec3<f32>, normal: vec3<f32>, seed: vec2<f32>, vertex_index: u32) -> VsOut {
    let view = mat3x3<f32>(u.view_col0.xyz, u.view_col1.xyz, u.view_col2.xyz);
    let view_t = transpose(view);
    let pivot = u.pivot_radius.xyz;
    let radius = u.pivot_radius.w;
    let extent = u.extent_shell.xyz;
    let shell = u.extent_shell.w;
    let strand_width = u.color_strand.w;
    let pass_kind = u.pass_info.x;

    let n = normalize(normal);
    var p = position;
    let rounded = (position - pivot) / extent;
    var shading_normal = normalize(n + 0.78 * rounded);
    var pile_position = position;

    let wave = 0.21 * sin(dot(position, vec3<f32>(0.11, 0.045, 0.08)))
        + 0.14 * sin(0.13 * position.y - 0.07 * position.z);
    let angle = 0.22 + 0.94 * (view * shading_normal).x + wave;
    let sweep = view_t * vec3<f32>(sin(angle), cos(angle), 0.18);
    let lean = sweep - n * dot(n, sweep);

    let sock = socket_distance(position, n);
    let d = sock.d;
    let local = sock.local;
    let seat = min(1.55, max(0.0, position.z) * 0.40);
    let dome = sqrt(max(0.0, 1.0 - dot(local.xy, local.xy)));
    let cap = mix(smoothstep(0.0, 1.3, -d), dome, local.z) * smoothstep(-0.15, 0.38, -d);
    let floor_depth = 1.0 - smoothstep(-0.15, 1.65, d);
    p.z = p.z + seat * (0.56 * cap - 0.98 * floor_depth);

    let loft = mix(0.07, 1.0, smoothstep(0.75, 3.7, d))
        * mix(0.10, 1.0, smoothstep(-0.2, 3.4, mouth_distance(position)));
    let lip = smoothstep(-0.10, 1.0, d) * (1.0 - smoothstep(1.0, 2.85, d));
    if (pass_kind == BODY) {
        p.z = p.z + seat * 0.15 * lip;
    }
    pile_position.z = p.z;

    var tip: f32 = 0.0;
    var variation: f32 = 0.5;
    var across: f32 = 0.0;
    if (pass_kind == SHELL) {
        p = p + n * shell * 1.10 * loft;
        p = p + lean * (1.05 * shell * loft);
    }
    if (pass_kind == STRAND) {
        tip = f32(vertex_index / 2u) / 3.0;
        across = f32(vertex_index % 2u) * 2.0 - 1.0;
        let up_ref = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(n.y) < 0.93);
        let tangent = normalize(cross(n, up_ref));
        let bitangent = cross(n, tangent);
        let flow = 2.3 * sin(0.24 * p.x + 0.13 * p.z + sin(0.22 * p.y))
            + 1.3 * sin(0.32 * p.y - 0.15 * p.x);
        let s_angle = flow + (seed.x - 0.5) * 2.6;
        var comb = lean + 0.24 * (tangent * cos(s_angle) + bitangent * sin(s_angle));
        if (d < 3.5) {
            let radial = normalize(local.xy * vec2<f32>(1.7, 1.0) + vec2<f32>(0.001));
            let along_edge = vec2<f32>(-radial.y, radial.x);
            let sgn = select(1.0, -1.0, dot(comb.xy, along_edge) < 0.0);
            comb = vec3<f32>(
                mix(comb.xy, along_edge * sgn, 0.88 * (1.0 - smoothstep(0.4, 3.5, d))),
                comb.z,
            );
        }
        let bend = cross(n, comb);
        let len = mix(1.6, 3.8, seed.y) * loft;
        let direction = n * (0.30 + 0.18 * tip)
            + comb * (0.93 - 0.12 * tip)
            + bend * (seed.x - 0.5) * 0.45 * tip;
        pile_position = pile_position + comb * (0.7 * len * tip);
        p = p + n * 0.52 * loft;
        let width = (0.073 + 0.11 * seed.y) * strand_width;
        p = p + 0.065 * n + len * tip * direction;
        let screen_dir = view * (direction + 0.06 * comb);
        let width_dir = normalize(vec2<f32>(-screen_dir.y, screen_dir.x) + vec2<f32>(0.0001, 0.0));
        p = p + view_t * vec3<f32>(width_dir * across * width * (1.0 - 0.94 * tip), 0.0);
        shading_normal = normalize(shading_normal + 0.19 * comb);
        variation = seed.x;
    }

    let projected = view * (p - pivot);
    var out: VsOut;
    // Map WebGL [-1, 1] depth (-projected.z / radius) into wgpu [0, 1] depth
    let ndc_z = 0.5 + 0.5 * (-projected.z / radius);
    out.clip_pos = vec4<f32>(projected.x / radius, -projected.y / radius, ndc_z, 1.0);
    out.p = vec3<f32>(p.xy, position.z);
    out.n = view * shading_normal;
    out.v = normal;
    out.pile_position = pile_position;
    out.lean = lean;
    out.root = position;
    out.tip = tip;
    out.variation = variation;
    out.across = across;
    out.pocket_depth = dot(position - p, n) / max(0.01, seat);
    return out;
}

@vertex
fn vs_mesh(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @builtin(vertex_index) vertex_index: u32,
) -> VsOut {
    return compute_vs(position, normal, vec2<f32>(0.5, 0.5), vertex_index);
}

@vertex
fn vs_strand(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) seed: vec2<f32>,
    @builtin(vertex_index) vertex_index: u32,
) -> VsOut {
    return compute_vs(position, normal, seed, vertex_index);
}

fn fiber_map(p: vec3<f32>, n: vec3<f32>) -> f32 {
    var w = pow(abs(n), vec3<f32>(5.0));
    w = w / max(0.001, w.x + w.y + w.z);
    let sx = textureSample(pile_tex, repeat_sampler, p.zy / 16.0).r;
    let sy = textureSample(pile_tex, repeat_sampler, p.xz / 16.0).r;
    let sz = textureSample(pile_tex, repeat_sampler, p.xy / 16.0).r;
    return dot(w, vec3<f32>(sx, sy, sz));
}

fn brushed_height(pile_position: vec3<f32>, lean: vec3<f32>, fewer_reads: u32) -> f32 {
    let uvw = pile_position / 15.0;
    let step_uv = lean * 0.019;
    var locks = 4.0 * textureSample(brushed_pile, repeat_sampler, uvw).r;
    if (fewer_reads != 0u) {
        locks = locks + 5.0 * (
            textureSample(brushed_pile, repeat_sampler, uvw + 1.4 * step_uv).r
            + textureSample(brushed_pile, repeat_sampler, uvw - 1.4 * step_uv).r
        );
        locks = locks
            + textureSample(brushed_pile, repeat_sampler, uvw + 3.0 * step_uv).r
            + textureSample(brushed_pile, repeat_sampler, uvw - 3.0 * step_uv).r;
    } else {
        for (var i: i32 = 1; i <= 3; i = i + 1) {
            let delta = f32(i) * step_uv;
            locks = locks + (4.0 - f32(i)) * (
                textureSample(brushed_pile, repeat_sampler, uvw + delta).r
                + textureSample(brushed_pile, repeat_sampler, uvw - delta).r
            );
        }
    }
    let tuft = textureSample(brushed_pile, repeat_sampler, uvw * 0.42).r;
    return clamp(0.5 + 1.65 * (locks / 16.0 - 0.5) + 0.16 * (tuft - 0.5), 0.0, 1.0);
}

fn dyed_fur(color: vec3<f32>, diffuse_level: f32, fiber_light: f32, pile_fill: f32) -> vec3<f32> {
    let value = max(color.r, max(color.g, color.b));
    let dye = color / max(value, 0.001);
    let weakest = min(dye.r, min(dye.g, dye.b));
    let scatter = (1.0 - dye) * (0.09 + 0.91 * (dye - weakest)) * clamp(1.85 * fiber_light, 0.0, 1.0);
    let brightness = clamp(value * diffuse_level + (0.35 + 0.65 * value) * fiber_light, 0.0, 1.0);
    return (dye + scatter) * brightness * pile_fill;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let view = mat3x3<f32>(u.view_col0.xyz, u.view_col1.xyz, u.view_col2.xyz);
    let body_color = u.color_strand.xyz;
    // A hair takes the color its root grows from.
    let paint = surface_paint(in.root);
    let color = mix(body_color, paint.rgb / max(paint.a, 0.001), paint.a);
    let ink = u.ink_flags.xyz;
    let shell = u.extent_shell.w;
    let pass_kind = u.pass_info.x;
    let fewer_reads = u.pass_info.y;
    let finish = u.pass_info.z;

    let n = normalize(in.n);
    let vn = normalize(in.v);
    let light = normalize(vec3<f32>(-0.52, -0.83, 0.62));
    let diffuse = dot(n, light);
    let wrap = clamp((diffuse + 0.65) / 1.65, 0.0, 1.0);
    let facing_light = clamp(0.66 + 0.34 * diffuse, 0.0, 1.0);
    var diffuse_level = 0.87 + 0.13 * wrap;
    var sheen = 0.014 * wrap * wrap;
    var rim_exposure = 1.0;

    // Evaluate all implicit-derivative samples in uniform control flow before any discard/branches.
    let height = brushed_height(in.pile_position, in.lean, fewer_reads);
    let fibers = fiber_map(in.p, vn);
    let sock = socket_distance(in.p, vn);
    let d = sock.d;
    let uv = sock.uv;
    let local = sock.local;
    let aa = max(0.15, fwidth(d));

    if (pass_kind == SHELL && d < 0.1) {
        discard;
    }
    if (pass_kind == STRAND && d < 0.10 - 0.08 * in.variation) {
        discard;
    }

    let pile_fill = 0.925 + 0.075 * smoothstep(0.22, 0.81, height);
    if (pass_kind == STRAND) {
        let edge = min(1.0, abs(in.across));
        let glint = smoothstep(0.08, 0.82, in.tip) * (1.0 - 0.32 * edge * edge);
        diffuse_level = diffuse_level * (0.935 + 0.11 * in.variation + 0.035 * clamp(in.tip, 0.0, 1.0));
        sheen = sheen + (0.012 + 0.20 * glint) * (0.44 + 0.56 * in.variation) * facing_light;
    } else {
        let layer = select(0.0, shell, pass_kind == SHELL);
        if (pass_kind == SHELL && height < 0.21 + 0.59 * layer) {
            discard;
        }
        diffuse_level = diffuse_level * (0.895 + 0.16 * height + 0.035 * layer);
        sheen = sheen + (0.012 + 0.13 * smoothstep(0.41, 0.86, height) + 0.022 * layer) * facing_light;
        rim_exposure = 0.80 + 0.34 * layer;
    }

    let grazing = 1.0 - smoothstep(0.09, 0.83, abs(n.z));
    let backlit = smoothstep(-0.20, 0.79, dot(n.xy, vec2<f32>(0.66, -0.75)));

    var upper = 0.0;
    var crease = 0.0;
    var pile_relief = 0.0;
    var contact = 0.0;
    var lip_light = 0.0;
    if (d < 3.7) {
        let dims = vec2<f32>(textureDimensions(eye_field, 0));
        let texel = 1.0 / dims;
        let gx = textureSampleLevel(eye_field, clamp_sampler, uv + vec2<f32>(texel.x, 0.0), 0.0).r
            - textureSampleLevel(eye_field, clamp_sampler, uv - vec2<f32>(texel.x, 0.0), 0.0).r;
        let gy = textureSampleLevel(eye_field, clamp_sampler, uv + vec2<f32>(0.0, texel.y), 0.0).r
            - textureSampleLevel(eye_field, clamp_sampler, uv - vec2<f32>(0.0, texel.y), 0.0).r;
        let g = vec2<f32>(gx, gy);
        let outward = g / max(length(g), 0.001);
        upper = dot(outward, normalize(vec2<f32>(0.96, -0.28)));
        let buried = smoothstep(-0.12, 0.82, in.pocket_depth);
        crease = (1.0 - smoothstep(-0.12, 1.65 + 1.30 * upper + 0.6 * (fibers - 0.5), d))
            * mix(0.24, 1.0, buried);
        if (pass_kind == STRAND) {
            pile_relief = ((in.tip - 0.46) * 0.16 + (fibers - 0.48) * 0.11)
                * (1.0 - smoothstep(1.5, 3.65, d));
        }
        contact = (1.0 - smoothstep(-0.04, 0.38, d)) * mix(0.35, 1.0, buried);
        let lip = smoothstep(0.03, 0.49, d) * (1.0 - smoothstep(1.10, 3.65, d));
        let gathered = clamp(0.22 - 0.52 * outward.x + 1.14 * outward.y, 0.0, 1.22);
        let tip_light = 0.14 + 0.22 * fibers;
        lip_light = tip_light * gathered * lip * mix(0.40, 1.0, local.z);
    }

    let occlusion = crease * (0.76 + 0.18 * upper);
    let fiber_light = (sheen + 0.46 * grazing * backlit * rim_exposure) * (1.0 - crease) + lip_light;
    diffuse_level = (diffuse_level * (1.0 - 0.48 * occlusion) + pile_relief)
        * (1.0 - (0.36 + 0.04 * upper) * contact);

    let backing = diffuse_level * pile_fill;
    let exposure = backing * backing * (0.72 + 0.39 * wrap) + 1.45 * fiber_light * pile_fill;
    let ramp = textureSampleLevel(dye_ramp, clamp_sampler, vec2<f32>(exposure / DYE_RAMP_RANGE, 0.5), 0.0);
    var base = ramp.rgb;
    if (ramp.a > 0.0) {
        base = mix(base, dyed_fur(body_color, diffuse_level, fiber_light, pile_fill), ramp.a);
    }
    if (paint.a > 0.002) {
        base = mix(base, dyed_fur(paint.rgb / paint.a, diffuse_level, fiber_light, pile_fill), paint.a);
    }

    if (finish == FINISH_MATTE) {
        base = matte_surface(color, n, light, d);
    }

    if (pass_kind == BODY && d < 3.7) {
        let curve = local.xy * 0.94;
        let dome = normalize(vec3<f32>(curve, sqrt(max(0.02, 1.0 - dot(curve, curve)))));
        let bead_normal = normalize(view * dome);
        var key = bead_normal.xy - vec2<f32>(0.59, -0.865);
        key = vec2<f32>(key.x - 0.76 * key.y, key.y) / vec2<f32>(0.55, 0.70);
        var fill = bead_normal.xy - vec2<f32>(0.61, -0.195);
        fill = vec2<f32>(fill.x - 0.37 * fill.y, fill.y) / vec2<f32>(0.47, 1.01);
        let strip_light = 0.38 * exp(-dot(key, key));
        let side_light = 0.13 * exp(-dot(fill, fill));
        let coat_bounce = 0.003 + 0.018 * pow(1.0 - clamp(bead_normal.z, 0.0, 1.0), 1.6);
        let ink_value = max(ink.r, max(ink.g, ink.b));
        var bead = ink * sqrt(ink_value) * (0.40 + 0.24 * bead_normal.z + 0.24 * ink_value) + color * coat_bounce;
        let reflection = mix(vec3<f32>(1.0), color, 0.28) * strip_light
            + mix(vec3<f32>(1.0), color, 0.72) * side_light;
        bead = bead + reflection * smoothstep(-0.12, 0.55, -d);
        base = mix(bead, base, smoothstep(-aa * 0.5, aa * 0.5, d));
    }

    return vec4<f32>(base, 1.0);
}
