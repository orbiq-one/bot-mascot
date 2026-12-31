//! Thin, fast WebAssembly bindings for bot-mascot.
//!
//! Default build has ZERO `wgpu`, ZERO `naga`, and ZERO `tiny-skia` — it runs all geometry,
//! validation, animation, 3D mesh/SDF/dye computation in Rust/WASM and paints directly onto
//! the browser's hardware-accelerated Canvas2D (`Path2d`) with zero pixel copies!
//!
//! Enable feature `wgpu-backend` to also bundle `tiny-skia` + `wgpu` inside WASM.

use bot_mascot_core::color::{parse_hex, Rgb};
use bot_mascot_core::path::{
    bounds, filled_area, flatten_path, parse_path, place_path, serialize_path, Bounds,
};
use bot_mascot_core::render::{loops_path, mat_mul};
use bot_mascot_core::validate::analyze_body;
use bot_mascot_core::{
    avatar_frame, build_volume, examples as core_examples, get_example as core_get_example,
    pointer_gaze, render_avatar_scene, render_avatar_svg, scene_frame, validate_avatar_value,
    Animator, AnimatorInput, AvatarBody, AvatarDefinition, AvatarDetail, AvatarEyes, AvatarMood,
    AvatarMotion, AvatarState, Box2D, EyeMark, FramePath, FrameShape, GazeTarget, PreparedAvatar,
    Rect, RenderOptions, Silhouette, StateInput, SurfacePaint, ValidationResult, ViewRotation,
    Volume, DEFAULT_COLOR, DEFAULT_DEPTH, DEFAULT_EYE_COLOR,
};
use bot_mascot_render::fluffy::{build_mesh, dye_ramp, MeshOptions};
use bot_mascot_render::glass::{bake_volume_3d, bake_volume_3d_with, GlassStyle, GRID_HI, GRID_LO};
use bot_mascot_render::shape::{Capsule, MaterialShape};
use bot_mascot_render::Material;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use wasm_bindgen::prelude::*;
use web_sys::{CanvasRenderingContext2d, CanvasWindingRule, HtmlCanvasElement, Path2d};

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsRenderOptions {
    color: Option<String>,
    eye_color: Option<String>,
    size: Option<f64>,
    depth: Option<f64>,
    view: Option<ViewRotation>,
    time: Option<f64>,
    gaze: Option<GazeTarget>,
    state: Option<String>,
    mood: Option<String>,
    motion: Option<String>,
    state_age: Option<f64>,
    reduced_motion: Option<bool>,
    detail: Option<String>,
}

impl JsRenderOptions {
    fn into_core(self) -> RenderOptions {
        RenderOptions {
            color: self.color,
            eye_color: self.eye_color,
            size: self.size,
            depth: self.depth,
            view: self.view,
            time: self.time,
            gaze: self.gaze,
            state: self
                .state
                .as_deref()
                .and_then(AvatarState::parse)
                .map(StateInput::BuiltIn),
            mood: self.mood.as_deref().and_then(AvatarMood::parse),
            motion: self.motion.as_deref().and_then(AvatarMotion::parse),
            state_age: self.state_age,
            motion_blend: None,
            reaction: None,
            reduced_motion: self.reduced_motion.unwrap_or(false),
            detail: self.detail.as_deref().and_then(AvatarDetail::parse).unwrap_or_default(),
        }
    }
}

fn parse_def(json: &str) -> Result<AvatarDefinition, JsValue> {
    serde_json::from_str(json).map_err(|e| JsValue::from_str(&format!("Invalid JSON: {e}")))
}

fn parse_opts(options_json: Option<String>) -> Result<RenderOptions, JsValue> {
    match options_json {
        Some(s) if !s.trim().is_empty() => {
            let parsed: JsRenderOptions = serde_json::from_str(&s)
                .map_err(|e| JsValue::from_str(&format!("Invalid options JSON: {e}")))?;
            Ok(parsed.into_core())
        }
        _ => Ok(RenderOptions::default()),
    }
}

/// Built-in material names as a JSON array, in display order.
#[wasm_bindgen(js_name = materialIdsJson)]
pub fn material_ids_json() -> String {
    serde_json::to_string(&Material::names().collect::<Vec<_>>()).unwrap_or_else(|_| "[]".into())
}

#[wasm_bindgen(js_name = validateAvatarJson)]
pub fn validate_avatar_json(json: &str) -> String {
    let val: serde_json::Value = match serde_json::from_str(json) {
        Ok(v) => v,
        Err(e) => {
            return serde_json::json!({ "ok": false, "errors": [e.to_string()] }).to_string();
        }
    };
    match validate_avatar_value(&val) {
        ValidationResult::Ok(def) => serde_json::json!({ "ok": true, "value": def }).to_string(),
        ValidationResult::Err(errors) => {
            serde_json::json!({ "ok": false, "errors": errors }).to_string()
        }
    }
}

#[wasm_bindgen(js_name = examplesJson)]
pub fn examples_json() -> String {
    serde_json::to_string(&core_examples()).unwrap()
}

#[wasm_bindgen(js_name = getExampleJson)]
pub fn get_example_json(id: &str) -> Option<String> {
    core_get_example(id).map(|e| serde_json::to_string(&e).unwrap())
}

#[wasm_bindgen(js_name = renderAvatarSvg)]
pub fn render_avatar_svg_wasm(
    definition_json: &str,
    options_json: Option<String>,
) -> Result<String, JsValue> {
    let def = parse_def(definition_json)?;
    let opts = parse_opts(options_json)?;
    render_avatar_svg(&def, &opts).map_err(|e| JsValue::from_str(&e))
}

/// The static silhouette of a built-in avatar's id or a definition's JSON:
/// `{"outline": "M…Z", "eyes": [{"x", "y", "width", "height"}, …]}`.
#[wasm_bindgen(js_name = avatarSilhouetteJson)]
pub fn avatar_silhouette_json(shape: &str) -> Result<String, JsValue> {
    let def = if shape.trim_start().starts_with('{') {
        parse_def(shape)?
    } else {
        core_get_example(shape).ok_or_else(|| JsValue::from_str(&format!("unknown shape: {shape}")))?
    };
    Silhouette::new(&def).map(|s| s.to_json()).map_err(|e| JsValue::from_str(&e))
}

#[wasm_bindgen(js_name = avatarFrameJson)]
pub fn avatar_frame_json(
    definition_json: &str,
    options_json: Option<String>,
) -> Result<String, JsValue> {
    let def = parse_def(definition_json)?;
    let opts = parse_opts(options_json)?;
    let frame = avatar_frame(&def, &opts).map_err(|e| JsValue::from_str(&e))?;
    serde_json::to_string(&frame).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen(js_name = renderAvatarScene)]
pub fn render_avatar_scene_wasm(
    definition_json: &str,
    depth: Option<f64>,
) -> Result<String, JsValue> {
    let def = parse_def(definition_json)?;
    render_avatar_scene(&def, depth).map_err(|e| JsValue::from_str(&e))
}

#[wasm_bindgen(js_name = sceneFrameJson)]
pub fn scene_frame_json(
    definition_json: &str,
    options_json: Option<String>,
) -> Result<String, JsValue> {
    let def = parse_def(definition_json)?;
    let opts = parse_opts(options_json)?;
    let frame = scene_frame(&def, &opts).map_err(|e| JsValue::from_str(&e))?;
    serde_json::to_string(&frame).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen(js_name = pointerGaze)]
pub fn pointer_gaze_wasm(
    px: f64,
    py: f64,
    left: f64,
    top: f64,
    width: f64,
    height: f64,
    origin_x: f64,
    origin_y: f64,
) -> Vec<f64> {
    let [gx, gy] = pointer_gaze(
        [px, py],
        Rect { left, top, width, height },
        Some([origin_x, origin_y]),
    );
    vec![gx, gy]
}

/// Compute the 96x1 RGBA OKLCH dye ramp for a hex color (used by WebGL2 fluffy shader).
#[wasm_bindgen(js_name = dyeRampRgba)]
pub fn dye_ramp_rgba(color_hex: &str) -> Vec<u8> {
    let rgb: Rgb = parse_hex(color_hex).unwrap_or([255.0, 106.0, 26.0]);
    dye_ramp(rgb)
}

/// Pre-built 3D fluffy mesh and bounds for direct WebGL2 buffer upload.
#[wasm_bindgen]
pub struct FluffyMeshData {
    vertices: Vec<f32>,
    indices: Vec<u32>,
    roots: Vec<f32>,
    coarse_start: u32,
    coarse_count: u32,
    fine_start: u32,
    fine_count: u32,
    cx: f64,
    cy: f64,
    rx: f32,
    ry: f32,
    rz: f32,
    radius: f64,
}

#[wasm_bindgen]
impl FluffyMeshData {
    #[wasm_bindgen(getter)]
    pub fn vertices(&self) -> Vec<f32> {
        self.vertices.clone()
    }
    #[wasm_bindgen(getter)]
    pub fn indices(&self) -> Vec<u32> {
        self.indices.clone()
    }
    #[wasm_bindgen(getter)]
    pub fn roots(&self) -> Vec<f32> {
        self.roots.clone()
    }
    #[wasm_bindgen(getter, js_name = coarseStart)]
    pub fn coarse_start(&self) -> u32 {
        self.coarse_start
    }
    #[wasm_bindgen(getter, js_name = coarseCount)]
    pub fn coarse_count(&self) -> u32 {
        self.coarse_count
    }
    #[wasm_bindgen(getter, js_name = fineStart)]
    pub fn fine_start(&self) -> u32 {
        self.fine_start
    }
    #[wasm_bindgen(getter, js_name = fineCount)]
    pub fn fine_count(&self) -> u32 {
        self.fine_count
    }
    #[wasm_bindgen(getter)]
    pub fn cx(&self) -> f64 {
        self.cx
    }
    #[wasm_bindgen(getter)]
    pub fn cy(&self) -> f64 {
        self.cy
    }
    #[wasm_bindgen(getter)]
    pub fn rx(&self) -> f32 {
        self.rx
    }
    #[wasm_bindgen(getter)]
    pub fn ry(&self) -> f32 {
        self.ry
    }
    #[wasm_bindgen(getter)]
    pub fn rz(&self) -> f32 {
        self.rz
    }
    #[wasm_bindgen(getter)]
    pub fn radius(&self) -> f64 {
        self.radius
    }
}

fn fluffy_mesh_data(shape: &MaterialShape<'_>, cell: f64) -> FluffyMeshData {
    let b = shape.bounds();
    let rx = (b.max_x - b.min_x) / 2.0;
    let ry = (b.max_y - b.min_y) / 2.0;
    let rz = shape.half_depth();
    let radius = ((rx * rx + ry * ry + rz * rz).sqrt() + 4.0).ceil();
    let mesh = build_mesh(shape, MeshOptions { cell, roots: true, ..MeshOptions::default() });
    FluffyMeshData {
        vertices: mesh.vertices,
        indices: mesh.indices,
        roots: mesh.roots,
        coarse_start: mesh.coarse.start,
        coarse_count: mesh.coarse.count,
        fine_start: mesh.fine.start,
        fine_count: mesh.fine.count,
        cx: b.min_x + rx,
        cy: b.min_y + ry,
        rx: rx as f32,
        ry: ry as f32,
        rz: rz as f32,
        radius,
    }
}

/// The mesh of an upright capsule around the origin: a state mark's dot or bar.
#[wasm_bindgen(js_name = buildCapsuleMesh)]
pub fn build_capsule_mesh(radius: f64, half_height: f64, cell: f64) -> FluffyMeshData {
    let bounds = Bounds { min_x: -radius, max_x: radius, min_y: -half_height, max_y: half_height };
    fluffy_mesh_data(&MaterialShape::Capsule(Capsule { bounds, radius }), cell)
}

fn glass_sdf_data_for_vol(vol: &Volume, hi_res: bool, metal: bool) -> GlassSdfData {
    let b = vol.bounds;
    let rx = (b.max_x - b.min_x) / 2.0;
    let ry = (b.max_y - b.min_y) / 2.0;
    let (nxy, nz) = if hi_res { GRID_HI } else { GRID_LO };
    let sdf = if metal {
        bake_volume_3d_with(vol, nxy, nz, &GlassStyle::Metal.sdf_options())
    } else {
        bake_volume_3d(vol, nxy, nz)
    };
    let radius = ((rx * rx + ry * ry + sdf.half_depth * sdf.half_depth).sqrt() + 4.0).ceil();
    GlassSdfData {
        data_f16: sdf.data_f16,
        nxy: nxy as u32,
        nz: sdf.nz as u32,
        box_min: sdf.box_min,
        box_span: sdf.box_span,
        voxel_step: sdf.voxel_step,
        cx: b.min_x + rx,
        cy: b.min_y + ry,
        bottom_y: sdf.bottom_y,
        radius,
        half_depth: sdf.half_depth,
        two_sided: sdf.two_sided,
    }
}

/// 3D volume for a custom vector mark (`?`, `zZz`, `♥`, etc.), matching native `bot-mascot-render`.
#[wasm_bindgen]
pub struct MarkVolumeData {
    vol: Volume,
    scale: f64,
    cx: f64,
    cy: f64,
    key: String,
}

#[wasm_bindgen]
impl MarkVolumeData {
    #[wasm_bindgen(getter)]
    pub fn scale(&self) -> f64 {
        self.scale
    }
    #[wasm_bindgen(getter)]
    pub fn cx(&self) -> f64 {
        self.cx
    }
    #[wasm_bindgen(getter)]
    pub fn cy(&self) -> f64 {
        self.cy
    }
    #[wasm_bindgen(getter)]
    pub fn key(&self) -> String {
        self.key.clone()
    }
    #[wasm_bindgen(js_name = buildFluffyMesh)]
    pub fn build_fluffy_mesh(&self, cell: f64) -> FluffyMeshData {
        fluffy_mesh_data(&MaterialShape::Volume(&self.vol), cell)
    }
    #[wasm_bindgen(js_name = bakeGlassSdf)]
    pub fn bake_glass_sdf(&self, hi_res: bool) -> GlassSdfData {
        glass_sdf_data_for_vol(&self.vol, hi_res, false)
    }
    #[wasm_bindgen(js_name = bakeMetalSdf)]
    pub fn bake_metal_sdf(&self, hi_res: bool) -> GlassSdfData {
        glass_sdf_data_for_vol(&self.vol, hi_res, true)
    }
    #[wasm_bindgen(js_name = paintLayersJson)]
    pub fn paint_layers_json(&self) -> String {
        "[]".into()
    }
}

#[wasm_bindgen(js_name = buildMarkVolume)]
pub fn build_mark_volume(d: &str, bx: f64, by: f64, bw: f64, bh: f64) -> Option<MarkVolumeData> {
    const RADIUS: f64 = 12.0;
    const CENTRE: f64 = 50.0;
    const FIT: f64 = 84.0;
    let box_ = Box2D { x: bx, y: by, w: bw, h: bh };
    let segs = parse_path(d, false).ok()?;
    let cx = box_.x + box_.w / 2.0;
    let cy = box_.y + box_.h / 2.0;
    let moved = |s: f64| place_path(&segs, [cx, cy], s, [CENTRE, CENTRE]);
    let fit = FIT / box_.w.max(box_.h);
    let polys = flatten_path(&moved(fit));
    let mut round = 0.0;
    for poly in &polys {
        let len = poly.len();
        for i in 0..len {
            let [x, y] = poly[i];
            let [nx, ny] = poly[(i + 1) % len];
            round += (nx - x).hypot(ny - y);
        }
    }
    let area = filled_area(&polys, bounds(&polys)) as f64;
    let stroke = (2.0 * area) / round;
    let scale = fit * (1.0f64).min((2.0 * RADIUS) / stroke);
    if !(stroke > 0.0 && scale.is_finite()) {
        return None;
    }
    let key = serialize_path(&moved(scale));
    let def = AvatarDefinition {
        version: 1,
        id: "mark".into(),
        name: "mark".into(),
        body: AvatarBody { path: key.clone() },
        eyes: AvatarEyes { x: CENTRE, y: CENTRE, spacing: 10.0, scale: 1.0 },
        details: Default::default(),
    };
    let body = analyze_body(&key, false).ok()?;
    let vol = build_volume(&def, 1.0, Some(&body));
    Some(MarkVolumeData { vol, scale, cx, cy, key: format!("mark|{key}") })
}

/// Pre-baked 3D R16F glass SDF (mirrored front to back unless `twoSided`) for direct WebGL2 3D texture upload.
#[wasm_bindgen]
pub struct GlassSdfData {
    data_f16: Vec<u16>,
    nxy: u32,
    nz: u32,
    box_min: [f32; 3],
    box_span: [f32; 3],
    voxel_step: [f32; 2],
    cx: f64,
    cy: f64,
    bottom_y: f64,
    radius: f64,
    half_depth: f64,
    two_sided: bool,
}

#[wasm_bindgen]
impl GlassSdfData {
    #[wasm_bindgen(getter, js_name = twoSided)]
    pub fn two_sided(&self) -> bool {
        self.two_sided
    }
    #[wasm_bindgen(getter, js_name = dataF16)]
    pub fn data_f16(&self) -> Vec<u16> {
        self.data_f16.clone()
    }
    #[wasm_bindgen(getter)]
    pub fn nxy(&self) -> u32 {
        self.nxy
    }
    #[wasm_bindgen(getter)]
    pub fn nz(&self) -> u32 {
        self.nz
    }
    #[wasm_bindgen(getter, js_name = boxMin)]
    pub fn box_min(&self) -> Vec<f32> {
        self.box_min.to_vec()
    }
    #[wasm_bindgen(getter, js_name = boxSpan)]
    pub fn box_span(&self) -> Vec<f32> {
        self.box_span.to_vec()
    }
    #[wasm_bindgen(getter, js_name = voxelStep)]
    pub fn voxel_step(&self) -> Vec<f32> {
        self.voxel_step.to_vec()
    }
    #[wasm_bindgen(getter)]
    pub fn cx(&self) -> f64 {
        self.cx
    }
    #[wasm_bindgen(getter)]
    pub fn cy(&self) -> f64 {
        self.cy
    }
    #[wasm_bindgen(getter, js_name = bottomY)]
    pub fn bottom_y(&self) -> f64 {
        self.bottom_y
    }
    #[wasm_bindgen(getter)]
    pub fn radius(&self) -> f64 {
        self.radius
    }
    #[wasm_bindgen(getter, js_name = halfDepth)]
    pub fn half_depth(&self) -> f64 {
        self.half_depth
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MaterialEyeInfo {
    key: String,
    cx: f64,
    cy: f64,
    w: f64,
    h: f64,
    span: f64,
    ez: f64,
    dx: f64,
    dy: f64,
    mark: EyeMark,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum OverlayShape {
    Mark {
        d: String,
        even_odd: bool,
        matrix: [f64; 6],
        /// Width and height of a mark that is a dot or upright bar around its origin.
        #[serde(skip_serializing_if = "Option::is_none")]
        capsule: Option<[f64; 2]>,
        #[serde(rename = "box", skip_serializing_if = "Option::is_none")]
        box_: Option<[f64; 4]>,
        #[serde(skip_serializing_if = "Option::is_none")]
        fill: Option<String>,
    },
    Ribbon {
        d: String,
        matrix: [f64; 6],
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        stops: Vec<String>,
        points: Vec<[f64; 2]>,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MaterialFramePayload {
    shape_key: String,
    root: [f64; 6],
    color: String,
    ink: String,
    color_rgb: [f32; 3],
    ink_rgb: [f32; 3],
    view: [f32; 9],
    surface_scale: f64,
    eyes: Vec<MaterialEyeInfo>,
    back_shapes: Vec<OverlayShape>,
    front_shapes: Vec<OverlayShape>,
    #[serde(skip_serializing_if = "Option::is_none")]
    paint_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mouth: Option<[f64; 6]>,
}

fn path_nums_box(d: &str, reach: f64) -> (f64, f64, f64, f64) {
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    let bytes = d.as_bytes();
    let mut i = 0;
    let mut is_x = true;
    while i < bytes.len() {
        let c = bytes[i];
        if c.is_ascii_digit() || c == b'-' || c == b'+' || c == b'.' {
            let start = i;
            i += 1;
            while i < bytes.len()
                && (bytes[i].is_ascii_digit()
                    || bytes[i] == b'.'
                    || bytes[i] == b'e'
                    || bytes[i] == b'E'
                    || ((bytes[i] == b'-' || bytes[i] == b'+')
                        && (bytes[i - 1] == b'e' || bytes[i - 1] == b'E')))
            {
                i += 1;
            }
            if let Ok(v) = d[start..i].parse::<f64>() {
                if is_x {
                    xs.push(v);
                } else {
                    ys.push(v);
                }
                is_x = !is_x;
            }
        } else {
            i += 1;
        }
    }
    if xs.is_empty() || ys.is_empty() {
        return (0.0, 0.0, 1.0, 1.0);
    }
    let min_x = xs.iter().copied().fold(f64::INFINITY, f64::min) - reach / 2.0;
    let max_x = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max) + reach / 2.0;
    let min_y = ys.iter().copied().fold(f64::INFINITY, f64::min) - reach / 2.0;
    let max_y = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max) + reach / 2.0;
    (min_x, min_y, (max_x - min_x).max(0.1), (max_y - min_y).max(0.1))
}

fn eye_mark_box(mark: &EyeMark) -> (f64, f64, f64, f64) {
    match mark {
        EyeMark::Pill { x, y, width, height, .. } => (*x, *y, *width, *height),
        EyeMark::Arc { d, stroke_width } => path_nums_box(d, *stroke_width),
        EyeMark::Path { d } => path_nums_box(d, 0.0),
    }
}

fn eye_mark_key(mark: &EyeMark) -> String {
    match mark {
        EyeMark::Pill { width, height, radius, .. } => format!("{width}|{height}|{radius}"),
        EyeMark::Arc { d, stroke_width } => format!("{stroke_width}|{d}"),
        EyeMark::Path { d } => d.clone(),
    }
}

/// Shared browser Canvas2D Path2D cache (replaces tiny-skia on the web with zero pixel copies).
#[wasm_bindgen]
pub struct WasmAvatarRenderer {
    paths: HashMap<String, (String, Path2d)>,
}

#[wasm_bindgen]
impl WasmAvatarRenderer {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            paths: HashMap::new(),
        }
    }

    #[wasm_bindgen(js_name = initGpu)]
    pub fn init_gpu(&self) -> Result<(), JsValue> {
        Ok(())
    }

    fn get_or_create_path(&mut self, id: &str, d: &str) -> Result<&Path2d, JsValue> {
        if self.paths.len() > 512 {
            self.paths.clear();
        }
        let needs_new = match self.paths.get(id) {
            Some((cached_d, _)) => cached_d != d,
            None => true,
        };
        if needs_new {
            let p2d = Path2d::new_with_path_string(d)?;
            self.paths.insert(id.to_string(), (d.to_string(), p2d));
        }
        Ok(&self.paths.get(id).unwrap().1)
    }
}

impl Default for WasmAvatarRenderer {
    fn default() -> Self {
        Self::new()
    }
}

/// Zero-JSON stateful avatar handle for fast 60+ FPS web animation.
#[wasm_bindgen]
pub struct WasmAvatar {
    def: AvatarDefinition,
    prepared: PreparedAvatar,
    animator: Animator,
    options: RenderOptions,
    material: Material,
    paint: Option<SurfacePaint>,
}

#[wasm_bindgen]
impl WasmAvatar {
    #[wasm_bindgen(constructor)]
    pub fn new(definition_json: &str, depth: Option<f64>) -> Result<WasmAvatar, JsValue> {
        let def = parse_def(definition_json)?;
        let prepared = PreparedAvatar::new(&def, depth).map_err(|e| JsValue::from_str(&e))?;
        let options = RenderOptions {
            depth,
            ..Default::default()
        };
        Ok(Self {
            def,
            prepared,
            animator: Animator::new(),
            options,
            material: Material::Flat,
            paint: None,
        })
    }

    #[wasm_bindgen(js_name = setDefinition)]
    pub fn set_definition(&mut self, definition_json: &str) -> Result<(), JsValue> {
        let def = parse_def(definition_json)?;
        if def == self.def {
            return Ok(());
        }
        self.prepared =
            PreparedAvatar::new(&def, self.options.depth).map_err(|e| JsValue::from_str(&e))?;
        self.def = def;
        Ok(())
    }

    #[wasm_bindgen(js_name = setDepth)]
    pub fn set_depth(&mut self, depth: Option<f64>) -> Result<(), JsValue> {
        if self.options.depth == depth {
            return Ok(());
        }
        self.options.depth = depth;
        self.prepared = PreparedAvatar::new(&self.def, depth).map_err(|e| JsValue::from_str(&e))?;
        Ok(())
    }

    #[wasm_bindgen(js_name = setColor)]
    pub fn set_color(&mut self, color: Option<String>) {
        self.options.color = color;
    }

    #[wasm_bindgen(js_name = setEyeColor)]
    pub fn set_eye_color(&mut self, eye_color: Option<String>) {
        self.options.eye_color = eye_color;
    }

    #[wasm_bindgen(js_name = setState)]
    pub fn set_state(&mut self, state: Option<String>) {
        self.options.state = state
            .as_deref()
            .and_then(AvatarState::parse)
            .map(StateInput::BuiltIn);
    }

    #[wasm_bindgen(js_name = setMood)]
    pub fn set_mood(&mut self, mood: Option<String>) {
        self.options.mood = mood.as_deref().and_then(AvatarMood::parse);
    }

    #[wasm_bindgen(js_name = setView)]
    pub fn set_view(&mut self, has_view: bool, yaw: f64, pitch: f64) {
        self.options.view = if has_view {
            Some(ViewRotation { yaw, pitch })
        } else {
            None
        };
    }

    #[wasm_bindgen(js_name = setReducedMotion)]
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.options.reduced_motion = reduced;
    }

    /// `full` (default) or `simple`: whether a v2 definition's features and mouth are drawn.
    #[wasm_bindgen(js_name = setDetail)]
    pub fn set_detail(&mut self, detail: Option<String>) {
        self.options.detail = detail.as_deref().and_then(AvatarDetail::parse).unwrap_or_default();
    }

    #[wasm_bindgen(js_name = setMaterial)]
    pub fn set_material(&mut self, material: &str) {
        self.material = Material::parse(material).unwrap_or(Material::Flat);
    }

    #[wasm_bindgen]
    pub fn poke(&mut self, now_ms: f64) {
        self.animator.poke(now_ms);
    }

    #[wasm_bindgen]
    pub fn pet(&mut self, now_ms: f64, strength: f64) {
        self.animator.pet(now_ms, strength);
    }

    #[wasm_bindgen(js_name = cancelReaction)]
    pub fn cancel_reaction(&mut self) {
        self.animator.cancel_reaction();
    }

    #[wasm_bindgen(js_name = renderSvg)]
    pub fn render_svg(&mut self, time_s: f64) -> String {
        self.options.time = Some(time_s);
        self.prepared.render_svg(&self.options)
    }

    /// Stable cache key for the current avatar shape + depth.
    #[wasm_bindgen(js_name = shapeKey)]
    pub fn shape_key(&self) -> String {
        format!(
            "{}|{}|{}|{}",
            self.def.id,
            self.def.body.path,
            self.options.depth.unwrap_or(DEFAULT_DEPTH),
            self.prepared.surface(self.options.detail).1
        )
    }

    /// The features and mouth behind the last material frame's `paintKey`, as seen from the front:
    /// `[side, color, path][]`, bottom first; side 0 is the front, 1 the back.
    #[wasm_bindgen(js_name = paintLayersJson)]
    pub fn paint_layers_json(&self) -> String {
        let layers: Vec<(u8, &str, String)> = self
            .paint
            .iter()
            .flat_map(|p| p.layers.iter().map(|l| (0, l)).chain(p.back.iter().map(|l| (1, l))))
            .map(|(side, (fill, loops))| (side, fill.as_str(), loops_path(loops)))
            .collect();
        serde_json::to_string(&layers).unwrap()
    }

    /// Build the 3D fluffy mesh (vertices, indices, roots, bounds) in Rust/WASM for WebGL2 upload.
    #[wasm_bindgen(js_name = buildFluffyMesh)]
    pub fn build_fluffy_mesh(&self, cell: f64) -> FluffyMeshData {
        let vol = self.prepared.surface(self.options.detail).0;
        fluffy_mesh_data(&MaterialShape::Volume(vol), cell)
    }

    /// Bake the 3D glass SDF (R16F u16 array + bounds) in Rust/WASM for WebGL2 3D texture upload.
    #[wasm_bindgen(js_name = bakeGlassSdf)]
    pub fn bake_glass_sdf(&self, hi_res: bool) -> GlassSdfData {
        let vol = self.prepared.surface(self.options.detail).0;
        let shape = MaterialShape::Volume(vol);
        let b = vol.bounds;
        let rx = (b.max_x - b.min_x) / 2.0;
        let ry = (b.max_y - b.min_y) / 2.0;
        let rz = shape.half_depth();
        let radius = ((rx * rx + ry * ry + rz * rz).sqrt() + 4.0).ceil();
        let (nxy, nz) = if hi_res { GRID_HI } else { GRID_LO };
        let sdf = bake_volume_3d(vol, nxy, nz);
        GlassSdfData {
            data_f16: sdf.data_f16,
            nxy: nxy as u32,
            nz: sdf.nz as u32,
            box_min: sdf.box_min,
            box_span: sdf.box_span,
            voxel_step: sdf.voxel_step,
            cx: b.min_x + rx,
            cy: b.min_y + ry,
            bottom_y: sdf.bottom_y,
            radius,
            half_depth: sdf.half_depth,
            two_sided: sdf.two_sided,
        }
    }

    /// Bake the 3D metal SDF (same layout as [`Self::bake_glass_sdf`], metal fillet/dome tuning).
    #[wasm_bindgen(js_name = bakeMetalSdf)]
    pub fn bake_metal_sdf(&self, hi_res: bool) -> GlassSdfData {
        let vol = self.prepared.surface(self.options.detail).0;
        let b = vol.bounds;
        let rx = (b.max_x - b.min_x) / 2.0;
        let ry = (b.max_y - b.min_y) / 2.0;
        let (nxy, nz) = if hi_res { GRID_HI } else { GRID_LO };
        let sdf = bake_volume_3d_with(vol, nxy, nz, &GlassStyle::Metal.sdf_options());
        let radius = ((rx * rx + ry * ry + sdf.half_depth * sdf.half_depth).sqrt() + 4.0).ceil();
        GlassSdfData {
            data_f16: sdf.data_f16,
            nxy: nxy as u32,
            nz: sdf.nz as u32,
            box_min: sdf.box_min,
            box_span: sdf.box_span,
            voxel_step: sdf.voxel_step,
            cx: b.min_x + rx,
            cy: b.min_y + ry,
            bottom_y: sdf.bottom_y,
            radius,
            half_depth: sdf.half_depth,
            two_sided: sdf.two_sided,
        }
    }

    /// Step the animator and return all per-frame data needed by the thin WebGL2 fluffy/glass renderer.
    #[allow(clippy::too_many_arguments)]
    #[wasm_bindgen(js_name = stepMaterialFrameJson)]
    pub fn step_material_frame_json(
        &mut self,
        now_ms: f64,
        time_s: f64,
        has_target: bool,
        target_x: f64,
        target_y: f64,
        hold: bool,
        pixels: u32,
    ) -> String {
        self.step_internal(now_ms, time_s, has_target, target_x, target_y, hold, pixels);
        let frame = self.prepared.live_frame(&self.options);
        self.paint = self.prepared.paint(&frame);
        let vol = self.prepared.surface(self.options.detail).0;
        let rgb: Rgb = parse_hex(&frame.color)
            .or_else(|| parse_hex(DEFAULT_COLOR))
            .unwrap();
        let ink_rgb: Rgb = parse_hex(&frame.ink)
            .or_else(|| parse_hex(DEFAULT_EYE_COLOR))
            .unwrap();
        let v = frame.surface.view;
        let view = [
            v.c_y as f32,
            (v.s_y * v.s_p) as f32,
            (-v.s_y * v.c_p) as f32,
            0.0,
            v.c_p as f32,
            v.s_p as f32,
            v.s_y as f32,
            (-v.c_y * v.s_p) as f32,
            v.facing as f32,
        ];

        let mut eyes = Vec::with_capacity(2);
        for (slot, eye) in frame.surface.eyes.iter().take(2).enumerate() {
            let (bx, by, bw, bh) = eye_mark_box(&eye.mark);
            let ez = vol.eye_z.get(slot).copied().unwrap_or(0.0);
            eyes.push(MaterialEyeInfo {
                key: eye_mark_key(&eye.mark),
                cx: bx + bw / 2.0,
                cy: by + bh / 2.0,
                w: bw,
                h: bh,
                span: bw.max(bh) + 2.0 * 3.8,
                ez,
                dx: eye.dx,
                dy: eye.dy,
                mark: eye.mark.clone(),
            });
        }

        let path_map: HashMap<&str, &FramePath> =
            frame.paths.iter().map(|fp| (fp.id.as_str(), fp)).collect();

        let mut back_shapes = Vec::new();
        let mut front_shapes = Vec::new();
        let mut seen_body = false;
        for shape in &frame.shapes {
            match shape {
                FrameShape::Slice { key, path, matrix } => {
                    if key.starts_with("mark-") {
                        if let Some(fp) = path_map.get(path.as_str()) {
                            let item = OverlayShape::Mark {
                                d: fp.d.clone(),
                                even_odd: fp.even_odd,
                                matrix: mat_mul(frame.root, *matrix),
                                capsule: fp.round.then_some([fp.box_.w, fp.box_.h]),
                                box_: (!fp.round).then_some([fp.box_.x, fp.box_.y, fp.box_.w, fp.box_.h]),
                                fill: fp.fill.clone(),
                            };
                            if seen_body {
                                front_shapes.push(item);
                            } else {
                                back_shapes.push(item);
                            }
                        }
                    } else {
                        seen_body = true;
                    }
                }
                // The shaders draw both on the body: eyes as sockets, features from the paint map.
                FrameShape::Eye { .. } | FrameShape::Paint { .. } => {}
                FrameShape::Ribbon { d, matrix, gradient, points, .. } => {
                    let item = OverlayShape::Ribbon {
                        d: d.clone(),
                        matrix: mat_mul(frame.root, *matrix),
                        x1: gradient.x1,
                        y1: gradient.y1,
                        x2: gradient.x2,
                        y2: gradient.y2,
                        stops: gradient.stops.clone(),
                        points: points.clone(),
                    };
                    if seen_body {
                        front_shapes.push(item);
                    } else {
                        back_shapes.push(item);
                    }
                }
            }
        }

        let payload = MaterialFramePayload {
            shape_key: self.shape_key(),
            root: frame.root,
            color: frame.color,
            ink: frame.ink,
            color_rgb: [(rgb[0] / 255.0) as f32, (rgb[1] / 255.0) as f32, (rgb[2] / 255.0) as f32],
            ink_rgb: [
                (ink_rgb[0] / 255.0) as f32,
                (ink_rgb[1] / 255.0) as f32,
                (ink_rgb[2] / 255.0) as f32,
            ],
            view,
            surface_scale: frame.surface.scale,
            eyes,
            back_shapes,
            front_shapes,
            paint_key: self.paint.as_ref().map(|p| p.key.clone()),
            mouth: self
                .paint
                .as_ref()
                .and_then(|p| p.mouth)
                .map(|m| [m.x, m.y, m.half, m.sag, m.open, m.r]),
        };
        serde_json::to_string(&payload).unwrap()
    }

    #[allow(clippy::too_many_arguments)]
    fn step_internal(
        &mut self,
        now_ms: f64,
        time_s: f64,
        has_target: bool,
        target_x: f64,
        target_y: f64,
        hold: bool,
        pixels: u32,
    ) {
        let target = if has_target && target_x.is_finite() && target_y.is_finite() {
            Some([target_x, target_y])
        } else {
            None
        };
        let step = self.animator.step(&AnimatorInput {
            now: now_ms,
            state: self.options.state.clone(),
            mood: self.options.mood,
            motion: None,
            target,
            hold,
            reduced_motion: self.options.reduced_motion,
        });
        self.options.time = Some(time_s);
        self.options.gaze = step.gaze;
        self.options.motion_blend = step.motion_blend;
        self.options.state_age = Some(step.state_age);
        self.options.reaction = step.reaction;
        self.options.size = Some(pixels as f64);
    }

    /// Zero-JSON, zero-copy hot path: step animator in Rust and paint directly onto browser Canvas2D!
    #[allow(clippy::too_many_arguments)]
    #[wasm_bindgen(js_name = stepAndPaintFlat)]
    pub fn step_and_paint_flat(
        &mut self,
        renderer: &mut WasmAvatarRenderer,
        canvas: &HtmlCanvasElement,
        now_ms: f64,
        time_s: f64,
        has_target: bool,
        target_x: f64,
        target_y: f64,
        hold: bool,
        pixels: u32,
        bleed: Option<f64>,
    ) -> Result<(), JsValue> {
        let bleed = bleed.unwrap_or(0.0).max(0.0);
        let span = 100.0 + 2.0 * bleed;
        let base_pixels = ((pixels as f64) * (100.0 / span)).round().max(1.0) as u32;
        self.step_internal(
            now_ms,
            time_s,
            has_target,
            target_x,
            target_y,
            hold,
            base_pixels,
        );
        let frame = self.prepared.live_frame(&self.options);
        if canvas.width() != pixels || canvas.height() != pixels {
            canvas.set_width(pixels);
            canvas.set_height(pixels);
        }
        let ctx = canvas
            .get_context("2d")?
            .ok_or_else(|| JsValue::from_str("2d canvas context unavailable"))?
            .dyn_into::<CanvasRenderingContext2d>()?;

        let scale = pixels as f64 / span;
        let off = bleed * scale;
        ctx.set_transform(1.0, 0.0, 0.0, 1.0, 0.0, 0.0)?;
        ctx.clear_rect(0.0, 0.0, pixels as f64, pixels as f64);
        ctx.set_line_cap("round");
        ctx.set_fill_style_str(&frame.color);
        ctx.set_stroke_style_str(&frame.ink);

        let paths: HashMap<&str, &FramePath> =
            frame.paths.iter().map(|fp| (fp.id.as_str(), fp)).collect();

        for shape in &frame.shapes {
            match shape {
                FrameShape::Slice { path, matrix, .. } => {
                    let m = mat_mul(frame.root, *matrix);
                    ctx.set_transform(
                        scale * m[0],
                        scale * m[1],
                        scale * m[2],
                        scale * m[3],
                        scale * m[4] + off,
                        scale * m[5] + off,
                    )?;
                    if let Some(fp) = paths.get(path.as_str()) {
                        let rule = if fp.even_odd {
                            CanvasWindingRule::Evenodd
                        } else {
                            CanvasWindingRule::Nonzero
                        };
                        let p2d = renderer.get_or_create_path(path, &fp.d)?;
                        if let Some(fill) = fp.fill.as_deref() {
                            ctx.set_fill_style_str(fill);
                            ctx.fill_with_path_2d_and_winding(p2d, rule);
                            ctx.set_fill_style_str(&frame.color);
                        } else {
                            ctx.fill_with_path_2d_and_winding(p2d, rule);
                        }
                    }
                }
                FrameShape::Eye { matrix, mark, .. } => {
                    let m = mat_mul(frame.root, *matrix);
                    ctx.set_transform(
                        scale * m[0],
                        scale * m[1],
                        scale * m[2],
                        scale * m[3],
                        scale * m[4] + off,
                        scale * m[5] + off,
                    )?;
                    ctx.set_fill_style_str(&frame.ink);
                    match mark {
                        EyeMark::Pill { x, y, width, height, radius } => {
                            let r = *radius;
                            ctx.begin_path();
                            ctx.move_to(x + r, *y);
                            let _ = ctx.arc_to(x + width, *y, x + width, y + height, r);
                            let _ = ctx.arc_to(x + width, y + height, *x, y + height, r);
                            let _ = ctx.arc_to(*x, y + height, *x, *y, r);
                            let _ = ctx.arc_to(*x, *y, x + width, *y, r);
                            ctx.close_path();
                            ctx.fill();
                        }
                        EyeMark::Arc { d, stroke_width } => {
                            ctx.set_line_width(*stroke_width);
                            let p2d = Path2d::new_with_path_string(d)?;
                            ctx.stroke_with_path(&p2d);
                        }
                        EyeMark::Path { d } => {
                            let p2d = Path2d::new_with_path_string(d)?;
                            ctx.fill_with_path_2d(&p2d);
                        }
                    }
                    ctx.set_fill_style_str(&frame.color);
                }
                FrameShape::Paint { matrix, loops, fill, .. } => {
                    let m = mat_mul(frame.root, *matrix);
                    ctx.set_transform(
                        scale * m[0],
                        scale * m[1],
                        scale * m[2],
                        scale * m[3],
                        scale * m[4] + off,
                        scale * m[5] + off,
                    )?;
                    ctx.begin_path();
                    for pts in loops {
                        for (i, p) in pts.iter().enumerate() {
                            if i == 0 {
                                ctx.move_to(p[0], p[1]);
                            } else {
                                ctx.line_to(p[0], p[1]);
                            }
                        }
                        ctx.close_path();
                    }
                    ctx.set_fill_style_str(fill);
                    ctx.fill();
                    ctx.set_fill_style_str(&frame.color);
                }
                FrameShape::Ribbon { d, matrix, gradient, points, .. } => {
                    let m = mat_mul(frame.root, *matrix);
                    ctx.set_transform(
                        scale * m[0],
                        scale * m[1],
                        scale * m[2],
                        scale * m[3],
                        scale * m[4] + off,
                        scale * m[5] + off,
                    )?;
                    let g = ctx.create_linear_gradient(
                        gradient.x1,
                        gradient.y1,
                        gradient.x2,
                        gradient.y2,
                    );
                    let n = gradient.stops.len();
                    for (idx, stop) in gradient.stops.iter().enumerate() {
                        let pos = if n > 1 { idx as f32 / (n - 1) as f32 } else { 0.0 };
                        let _ = g.add_color_stop(pos, stop);
                    }
                    ctx.set_fill_style_canvas_gradient(&g);
                    if !points.is_empty() {
                        ctx.begin_path();
                        ctx.move_to(points[0][0], points[0][1]);
                        for &[px, py] in points.iter().skip(1) {
                            ctx.line_to(px, py);
                        }
                        ctx.close_path();
                        ctx.fill();
                    } else {
                        let p2d = Path2d::new_with_path_string(d)?;
                        ctx.fill_with_path_2d(&p2d);
                    }
                    ctx.set_fill_style_str(&frame.color);
                }
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    #[wasm_bindgen(js_name = stepAndPaintGpu)]
    pub fn step_and_paint_gpu(
        &mut self,
        renderer: &mut WasmAvatarRenderer,
        canvas: &HtmlCanvasElement,
        now_ms: f64,
        time_s: f64,
        has_target: bool,
        target_x: f64,
        target_y: f64,
        hold: bool,
        pixels: u32,
        bleed: Option<f64>,
    ) -> Result<(), JsValue> {
        self.step_and_paint_flat(
            renderer, canvas, now_ms, time_s, has_target, target_x, target_y, hold, pixels, bleed,
        )
    }

    #[allow(clippy::too_many_arguments)]
    #[wasm_bindgen(js_name = stepFrameCount)]
    pub fn step_frame_count(
        &mut self,
        now_ms: f64,
        time_s: f64,
        has_target: bool,
        target_x: f64,
        target_y: f64,
        hold: bool,
        pixels: u32,
    ) -> usize {
        self.step_internal(now_ms, time_s, has_target, target_x, target_y, hold, pixels);
        self.prepared.live_frame(&self.options).shapes.len()
    }
}

#[wasm_bindgen(js_name = wasmMemoryBytes)]
pub fn wasm_memory_bytes() -> usize {
    let mem: js_sys::WebAssembly::Memory = wasm_bindgen::memory().unchecked_into();
    let buf: js_sys::ArrayBuffer = mem.buffer().unchecked_into();
    buf.byte_length() as usize
}
