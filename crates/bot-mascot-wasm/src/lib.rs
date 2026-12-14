//! Thin, fast WebAssembly bindings for bot-mascot.
//!
//! Default build has ZERO `wgpu`, ZERO `naga`, and ZERO `tiny-skia` — it runs all geometry,
//! validation, animation, 3D mesh/SDF/dye computation in Rust/WASM and paints directly onto
//! the browser's hardware-accelerated Canvas2D (`Path2d`) with zero pixel copies!
//!
//! Enable feature `wgpu-backend` to also bundle `tiny-skia` + `wgpu` inside WASM.

use bot_mascot_core::color::{parse_hex, Rgb};
use bot_mascot_core::render::mat_mul;
use bot_mascot_core::{
    avatar_frame, examples as core_examples, get_example as core_get_example, pointer_gaze,
    render_avatar_scene, render_avatar_svg, scene_frame, validate_avatar_value, Animator,
    AnimatorInput, AvatarDefinition, AvatarMood, AvatarMotion, AvatarState, EyeMark, FrameShape,
    GazeTarget, PreparedAvatar, Rect, RenderOptions, StateInput, ValidationResult, ViewRotation,
};
use bot_mascot_render::fluffy::{build_mesh, dye_ramp, MeshOptions};
use bot_mascot_render::glass::{bake_volume_3d, GRID_HI, GRID_LO};
use bot_mascot_render::shape::MaterialShape;
use bot_mascot_render::Material;
use serde::Deserialize;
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
            reduced_motion: self.reduced_motion.unwrap_or(false),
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

    #[wasm_bindgen(js_name = setMaterial)]
    pub fn set_material(&mut self, material: &str) {
        self.material = Material::parse(material).unwrap_or(Material::Flat);
    }

    #[wasm_bindgen(js_name = renderSvg)]
    pub fn render_svg(&mut self, time_s: f64) -> String {
        self.options.time = Some(time_s);
        self.prepared.render_svg(&self.options)
    }

    /// Build the 3D fluffy mesh (vertices, indices, roots) in Rust/WASM for direct WebGL2 upload.
    #[wasm_bindgen(js_name = buildFluffyMeshVerts)]
    pub fn build_fluffy_mesh_verts(&self) -> Vec<f32> {
        build_mesh(&MaterialShape::Volume(self.prepared.volume()), MeshOptions::default()).vertices
    }

    /// Bake the 3D glass SDF (R16F u16 array) in Rust/WASM for direct WebGL2 3D texture upload.
    #[wasm_bindgen(js_name = bakeGlassSdfF16)]
    pub fn bake_glass_sdf_f16(&self, hi_res: bool) -> Vec<u16> {
        let (nxy, nz) = if hi_res { GRID_HI } else { GRID_LO };
        bake_volume_3d(self.prepared.volume(), nxy, nz).data_f16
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
    ) -> Result<(), JsValue> {
        self.step_internal(now_ms, time_s, has_target, target_x, target_y, hold, pixels);
        let frame = self.prepared.live_frame(&self.options);
        if canvas.width() != pixels || canvas.height() != pixels {
            canvas.set_width(pixels);
            canvas.set_height(pixels);
        }
        let ctx = canvas
            .get_context("2d")?
            .ok_or_else(|| JsValue::from_str("2d canvas context unavailable"))?
            .dyn_into::<CanvasRenderingContext2d>()?;

        let scale = pixels as f64 / 100.0;
        ctx.set_transform(1.0, 0.0, 0.0, 1.0, 0.0, 0.0)?;
        ctx.clear_rect(0.0, 0.0, pixels as f64, pixels as f64);
        ctx.set_line_cap("round");
        ctx.set_fill_style_str(&frame.color);
        ctx.set_stroke_style_str(&frame.ink);

        let mut path_rules: HashMap<&str, (&str, CanvasWindingRule)> =
            HashMap::with_capacity(frame.paths.len());
        for fp in &frame.paths {
            let rule = if fp.even_odd {
                CanvasWindingRule::Evenodd
            } else {
                CanvasWindingRule::Nonzero
            };
            path_rules.insert(&fp.id, (&fp.d, rule));
        }

        for shape in &frame.shapes {
            match shape {
                FrameShape::Slice { path, matrix, .. } => {
                    let m = mat_mul(frame.root, *matrix);
                    ctx.set_transform(
                        scale * m[0],
                        scale * m[1],
                        scale * m[2],
                        scale * m[3],
                        scale * m[4],
                        scale * m[5],
                    )?;
                    if let Some(&(d, rule)) = path_rules.get(path.as_str()) {
                        let p2d = renderer.get_or_create_path(path, d)?;
                        ctx.fill_with_path_2d_and_winding(p2d, rule);
                    }
                }
                FrameShape::Eye { matrix, mark, .. } => {
                    let m = mat_mul(frame.root, *matrix);
                    ctx.set_transform(
                        scale * m[0],
                        scale * m[1],
                        scale * m[2],
                        scale * m[3],
                        scale * m[4],
                        scale * m[5],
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
                FrameShape::Ribbon { d, matrix, gradient, points, .. } => {
                    let m = mat_mul(frame.root, *matrix);
                    ctx.set_transform(
                        scale * m[0],
                        scale * m[1],
                        scale * m[2],
                        scale * m[3],
                        scale * m[4],
                        scale * m[5],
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
    ) -> Result<(), JsValue> {
        self.step_and_paint_flat(
            renderer, canvas, now_ms, time_s, has_target, target_x, target_y, hold, pixels,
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
