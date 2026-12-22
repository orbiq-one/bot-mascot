use crate::flat::{hex_to_sk_color, matrix_to_skia, paint_eye_on_pixmap, paint_loops_on_pixmap, paint_ribbon_on_pixmap, svg_path_to_skia};
use crate::fluffy::{FluffyFinish, FluffyRenderer, RenderedMaterial};
use crate::glass::{GlassRenderer, GlassStyle};
use crate::shape::{Capsule, MaterialShape};
use crate::{Material, RenderedAvatar};
use bot_mascot_core::path::{filled_area, flatten_path, parse_path, place_path, serialize_path, Bounds};
use bot_mascot_core::render::{avatar_frame, mat_mul, view_basis};
use bot_mascot_core::validate::analyze_body;
use bot_mascot_core::{
    build_volume, AvatarBody, AvatarDefinition, AvatarEyes, AvatarFrame, Box2D, FrameShape,
    PreparedAvatar, RenderOptions, SurfacePaint, Volume, DEFAULT_COLOR, DEFAULT_EYE_COLOR,
};
use crate::soft::{soft_mark, soft_sprite, SoftMaterial, SPRITE_SIZE};
use std::collections::HashMap;
use std::sync::Arc;
use tiny_skia::{
    FillRule, Paint, Path, Pixmap, Transform,
};

struct CachedSoftSprite {
    size: u32,
    premultiplied: Vec<u8>,
}

struct GpuState {
    device: wgpu::Device,
    queue: wgpu::Queue,
    fluffy: Option<FluffyRenderer>,
    glass: Option<GlassRenderer>,
    metal: Option<GlassRenderer>,
}

/// The fluffy-renderer finish that draws `material` (matte is fluffy without the pile).
fn fluffy_finish(material: Material) -> FluffyFinish {
    if material == Material::Matte {
        FluffyFinish::Matte
    } else {
        FluffyFinish::Fluffy
    }
}

/// Unified avatar renderer supporting `Flat`, `Fluffy`, `Glass`, `Matte`, `Metal`, and `Soft` materials.
pub struct AvatarRenderer {
    gpu: Option<GpuState>,
    path_cache: HashMap<String, (String, Option<Path>)>,
    pixmap_scratch: Option<Pixmap>,
    straight_scratch: Vec<u8>,
    soft_cache: HashMap<String, Arc<CachedSoftSprite>>,
    mark_cache: HashMap<String, Option<Arc<MarkVolume>>>,
}

type MarkVolume = (Volume, f64, f64, f64, String);

impl AvatarRenderer {
    /// Create a renderer without initializing GPU yet (flat/soft work immediately; on native,
    /// GPU materials lazily initialize a headless wgpu device on first use).
    pub fn new() -> Self {
        Self {
            gpu: None,
            path_cache: HashMap::new(),
            pixmap_scratch: None,
            straight_scratch: Vec::new(),
            soft_cache: HashMap::new(),
            mark_cache: HashMap::new(),
        }
    }

    /// Create a renderer backed by an existing `wgpu::Device` and `wgpu::Queue`.
    pub fn from_wgpu(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        Self {
            gpu: Some(GpuState {
                device,
                queue,
                fluffy: None,
                glass: None,
                metal: None,
            }),
            path_cache: HashMap::new(),
            pixmap_scratch: None,
            straight_scratch: Vec::new(),
            soft_cache: HashMap::new(),
            mark_cache: HashMap::new(),
        }
    }

    /// Number of cached parsed 2D vector paths.
    pub fn cached_path_count(&self) -> usize {
        self.path_cache.len()
    }

    /// Cached premultiplied CPU soft sprite for a body outline and colour (None for non-hex colours).
    fn cached_soft_sprite(&mut self, d: &str, color: &str) -> Option<Arc<CachedSoftSprite>> {
        let key = format!("{d}|{color}");
        if let Some(hit) = self.soft_cache.get(&key) {
            return Some(hit.clone());
        }
        let sprite = soft_sprite(d, color, &SoftMaterial::default(), SPRITE_SIZE, 270.0)?;
        let cached = Arc::new(CachedSoftSprite {
            size: sprite.size as u32,
            premultiplied: sprite.premultiplied(),
        });
        if self.soft_cache.len() >= 96 {
            self.soft_cache.clear();
        }
        self.soft_cache.insert(key, cached.clone());
        Some(cached)
    }

    /// A mark's soft sprite and the area it covers in the mark's own units.
    fn cached_soft_mark(
        &mut self,
        d: &str,
        box_: Box2D,
        round: bool,
        color: &str,
    ) -> Option<(Arc<CachedSoftSprite>, Box2D)> {
        let (placed, area) = soft_mark(d, box_, round)?;
        Some((self.cached_soft_sprite(&placed, color)?, area))
    }

    /// Soft needs no GPU: the body faces front (as in open-bot-avatar) and is one cached sprite.
    #[allow(clippy::too_many_arguments)]
    fn render_soft_frame(
        &mut self,
        body_path: &str,
        options: &RenderOptions,
        build: impl FnOnce(&RenderOptions) -> Result<AvatarFrame, String>,
        pixels: u32,
        scale: f64,
        off_x: f64,
        off_y: f64,
    ) -> Result<Pixmap, String> {
        let mut front = options.clone();
        front.view = Some(bot_mascot_core::ViewRotation { yaw: 0.0, pitch: 0.0 });
        let frame = build(&front)?;
        let soft = self.cached_soft_sprite(body_path, &frame.color);
        let material = if soft.is_some() { Material::Soft } else { Material::Flat };
        Ok(self.composite_frame(&frame, material, None, soft.as_deref(), pixels, scale, off_x, off_y))
    }

    fn ensure_cached_paths(&mut self, frame: &AvatarFrame) {
        if self.path_cache.len() > 512 {
            self.path_cache.clear();
        }
        for fp in &frame.paths {
            let needs_parse = match self.path_cache.get(&fp.id) {
                Some((cached_d, _)) => cached_d != &fp.d,
                None => true,
            };
            if needs_parse {
                let parsed = svg_path_to_skia(&fp.d);
                self.path_cache.insert(fp.id.clone(), (fp.d.clone(), parsed));
            }
        }
    }

    fn take_clean_pixmap(&mut self, pixels: u32) -> Pixmap {
        match self.pixmap_scratch.take() {
            Some(mut pm) if pm.width() == pixels && pm.height() == pixels => {
                pm.data_mut().fill(0);
                pm
            }
            _ => Pixmap::new(pixels, pixels).expect("valid pixmap size"),
        }
    }

    fn write_straight_from_pixmap(&mut self, pm: &Pixmap) -> &[u8] {
        let src = pm.data();
        self.straight_scratch.resize(src.len(), 0);
        for (dst_px, src_px) in self
            .straight_scratch
            .chunks_exact_mut(4)
            .zip(src.chunks_exact(4))
        {
            let a = src_px[3];
            if a == 0 {
                dst_px.copy_from_slice(&[0, 0, 0, 0]);
            } else if a == 255 {
                dst_px.copy_from_slice(src_px);
            } else {
                let inv = 255.0 / a as f32;
                dst_px[0] = ((src_px[0] as f32 * inv).min(255.0) + 0.5) as u8;
                dst_px[1] = ((src_px[1] as f32 * inv).min(255.0) + 0.5) as u8;
                dst_px[2] = ((src_px[2] as f32 * inv).min(255.0) + 0.5) as u8;
                dst_px[3] = a;
            }
        }
        &self.straight_scratch
    }

    /// Asynchronously initialize a headless `wgpu` device (required on WASM/WebGPU before using fluffy/glass).
    pub async fn init_gpu_async(&mut self) -> Result<(), String> {
        if self.gpu.is_some() {
            return Ok(());
        }
        let instance = wgpu::Instance::default();
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
            })
            .await
            .ok_or_else(|| "no suitable wgpu adapter found".to_string())?;
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("bot-mascot-device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                        .using_resolution(adapter.limits()),
                    memory_hints: wgpu::MemoryHints::Performance,
                },
                None,
            )
            .await
            .map_err(|e| format!("failed to request wgpu device: {e}"))?;
        self.gpu = Some(GpuState {
            device,
            queue,
            fluffy: None,
            glass: None,
            metal: None,
        });
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn ensure_gpu_sync(&mut self) -> bool {
        if self.gpu.is_none() {
            let _ = pollster::block_on(self.init_gpu_async());
        }
        self.gpu.is_some()
    }

    #[cfg(target_arch = "wasm32")]
    fn ensure_gpu_sync(&mut self) -> bool {
        self.gpu.is_some()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_material_shape(
        &mut self,
        material: Material,
        shape_key: &str,
        shape: &MaterialShape<'_>,
        view: bot_mascot_core::ViewBasis,
        color: &str,
        ink: &str,
        eyes: &[bot_mascot_core::SurfaceEye],
        paint: Option<&SurfacePaint>,
        scale: f64,
    ) -> Option<RenderedMaterial> {
        if matches!(material, Material::Flat | Material::Soft) {
            return None;
        }
        if !self.ensure_gpu_sync() {
            return None;
        }
        let gpu = self.gpu.as_mut()?;
        match material {
            Material::Flat | Material::Soft => None,
            Material::Fluffy | Material::Matte => {
                let r = gpu
                    .fluffy
                    .get_or_insert_with(|| FluffyRenderer::new(&gpu.device, &gpu.queue));
                Some(r.render_to_rgba(
                    &gpu.device,
                    &gpu.queue,
                    shape_key,
                    shape,
                    view,
                    color,
                    ink,
                    eyes,
                    paint,
                    scale,
                    fluffy_finish(material),
                ))
            }
            Material::Glass => {
                let r = gpu
                    .glass
                    .get_or_insert_with(|| GlassRenderer::new(&gpu.device, &gpu.queue));
                Some(r.render_to_rgba(
                    &gpu.device,
                    &gpu.queue,
                    shape_key,
                    shape,
                    view,
                    color,
                    ink,
                    eyes,
                    paint,
                    scale,
                ))
            }
            Material::Metal => {
                let r = gpu
                    .metal
                    .get_or_insert_with(|| GlassRenderer::with_style(&gpu.device, &gpu.queue, GlassStyle::Metal));
                Some(r.render_to_rgba(
                    &gpu.device,
                    &gpu.queue,
                    shape_key,
                    shape,
                    view,
                    color,
                    ink,
                    eyes,
                    paint,
                    scale,
                ))
            }
        }
    }

    /// Render an avatar definition at `pixels x pixels` covering the `0 0 100 100` viewBox.
    pub fn render(
        &mut self,
        def: &AvatarDefinition,
        options: &RenderOptions,
        material: Material,
        pixels: u32,
    ) -> Result<RenderedAvatar, String> {
        self.render_viewport(def, options, material, pixels, 0.0, 0.0, 100.0)
    }

    /// Async render (required on `wasm32-unknown-unknown` for GPU fluffy/glass materials).
    pub async fn render_async(
        &mut self,
        def: &AvatarDefinition,
        options: &RenderOptions,
        material: Material,
        pixels: u32,
    ) -> Result<RenderedAvatar, String> {
        self.render_viewport_async(def, options, material, pixels, 0.0, 0.0, 100.0)
            .await
    }

    /// Async render into a custom viewBox square `(origin_x, origin_y, span)`.
    #[allow(clippy::too_many_arguments)]
    pub async fn render_viewport_async(
        &mut self,
        def: &AvatarDefinition,
        options: &RenderOptions,
        material: Material,
        pixels: u32,
        origin_x: f64,
        origin_y: f64,
        span: f64,
    ) -> Result<RenderedAvatar, String> {
        if material == Material::Soft && options.depth != Some(0.0) {
            let scale = pixels as f64 / span;
            let pm = self.render_soft_frame(&def.body.path, options, |o| avatar_frame(def, o), pixels, scale, origin_x * scale, origin_y * scale)?;
            return Ok(RenderedAvatar { width: pixels, height: pixels, data: pm.take() });
        }
        let frame = avatar_frame(def, options)?;
        if material == Material::Flat || options.depth == Some(0.0) {
            let pm = crate::flat::paint_flat_frame(&frame, pixels, pixels, origin_x, origin_y, span);
            return Ok(RenderedAvatar {
                width: pixels,
                height: pixels,
                data: pm.take(),
            });
        }
        if self.gpu.is_none() && self.init_gpu_async().await.is_err() {
            let pm = crate::flat::paint_flat_frame(&frame, pixels, pixels, origin_x, origin_y, span);
            return Ok(RenderedAvatar {
                width: pixels,
                height: pixels,
                data: pm.take(),
            });
        }

        let prepared = PreparedAvatar::new(def, options.depth)?;
        let (volume, surface_id) = prepared.surface(options.detail);
        let paint = prepared.paint(&frame);
        let scale = pixels as f64 / span;
        let off_x = origin_x * scale;
        let off_y = origin_y * scale;
        let coat = if frame.surface.scale > 0.001 {
            self.render_material_shape_async(
                material,
                surface_id,
                &MaterialShape::Volume(volume),
                frame.surface.view,
                &frame.color,
                &frame.ink,
                &frame.surface.eyes,
                paint.as_ref(),
                scale,
            )
            .await
        } else {
            None
        };

        let pixmap = self.composite_frame(
            &frame,
            material,
            coat.as_ref(),
            None,
            pixels,
            scale,
            off_x,
            off_y,
        );
        Ok(RenderedAvatar {
            width: pixels,
            height: pixels,
            data: pixmap.take(),
        })
    }

    #[allow(clippy::too_many_arguments)]
    async fn render_material_shape_async(
        &mut self,
        material: Material,
        shape_key: &str,
        shape: &MaterialShape<'_>,
        view: bot_mascot_core::ViewBasis,
        color: &str,
        ink: &str,
        eyes: &[bot_mascot_core::SurfaceEye],
        paint: Option<&SurfacePaint>,
        scale: f64,
    ) -> Option<RenderedMaterial> {
        let gpu = self.gpu.as_mut()?;
        match material {
            Material::Flat | Material::Soft => None,
            Material::Fluffy | Material::Matte => {
                let r = gpu
                    .fluffy
                    .get_or_insert_with(|| FluffyRenderer::new(&gpu.device, &gpu.queue));
                Some(
                    r.render_to_rgba_async(
                        &gpu.device,
                        &gpu.queue,
                        shape_key,
                        shape,
                        view,
                        color,
                        ink,
                        eyes,
                        paint,
                        scale,
                        fluffy_finish(material),
                    )
                    .await,
                )
            }
            Material::Glass => {
                let r = gpu
                    .glass
                    .get_or_insert_with(|| GlassRenderer::new(&gpu.device, &gpu.queue));
                Some(
                    r.render_to_rgba_async(
                        &gpu.device,
                        &gpu.queue,
                        shape_key,
                        shape,
                        view,
                        color,
                        ink,
                        eyes,
                        paint,
                        scale,
                    )
                    .await,
                )
            }
            Material::Metal => {
                let r = gpu
                    .metal
                    .get_or_insert_with(|| GlassRenderer::with_style(&gpu.device, &gpu.queue, GlassStyle::Metal));
                Some(
                    r.render_to_rgba_async(
                        &gpu.device,
                        &gpu.queue,
                        shape_key,
                        shape,
                        view,
                        color,
                        ink,
                        eyes,
                        paint,
                        scale,
                    )
                    .await,
                )
            }
        }
    }

    /// Zero-allocation flat render of a pre-prepared avatar into an internal straight-RGBA buffer.
    pub fn render_prepared_flat_straight(
        &mut self,
        prepared: &PreparedAvatar,
        options: &RenderOptions,
        pixels: u32,
    ) -> &[u8] {
        let frame = prepared.live_frame(options);
        let scale = pixels as f64 / 100.0;
        let pm = self.composite_frame(&frame, Material::Flat, None, None, pixels, scale, 0.0, 0.0);
        self.write_straight_from_pixmap(&pm);
        self.pixmap_scratch = Some(pm);
        &self.straight_scratch
    }

    /// Async render of a pre-prepared avatar (flat, fluffy, or glass) into an internal straight-RGBA buffer.
    pub async fn render_prepared_straight_async(
        &mut self,
        prepared: &PreparedAvatar,
        options: &RenderOptions,
        material: Material,
        pixels: u32,
    ) -> &[u8] {
        if material == Material::Soft && options.depth != Some(0.0) {
            let scale = pixels as f64 / 100.0;
            let body = prepared.definition().body.path.clone();
            if let Ok(pm) = self.render_soft_frame(&body, options, |o| Ok(prepared.live_frame(o)), pixels, scale, 0.0, 0.0) {
                self.write_straight_from_pixmap(&pm);
                self.pixmap_scratch = Some(pm);
                return &self.straight_scratch;
            }
        }
        let frame = prepared.live_frame(options);
        let scale = pixels as f64 / 100.0;
        if material == Material::Flat || options.depth == Some(0.0) {
            let pm = self.composite_frame(&frame, Material::Flat, None, None, pixels, scale, 0.0, 0.0);
            self.write_straight_from_pixmap(&pm);
            self.pixmap_scratch = Some(pm);
            return &self.straight_scratch;
        }
        if self.gpu.is_none() && self.init_gpu_async().await.is_err() {
            let pm = self.composite_frame(&frame, Material::Flat, None, None, pixels, scale, 0.0, 0.0);
            self.write_straight_from_pixmap(&pm);
            self.pixmap_scratch = Some(pm);
            return &self.straight_scratch;
        }
        let (volume, surface_id) = prepared.surface(options.detail);
        let paint = prepared.paint(&frame);
        let coat = if frame.surface.scale > 0.001 {
            self.render_material_shape_async(
                material,
                surface_id,
                &MaterialShape::Volume(volume),
                frame.surface.view,
                &frame.color,
                &frame.ink,
                &frame.surface.eyes,
                paint.as_ref(),
                scale,
            )
            .await
        } else {
            None
        };
        let pm = self.composite_frame(&frame, material, coat.as_ref(), None, pixels, scale, 0.0, 0.0);
        self.write_straight_from_pixmap(&pm);
        self.pixmap_scratch = Some(pm);
        &self.straight_scratch
    }

    /// Render an avatar definition at `pixels x pixels` covering a custom viewBox square `(origin_x, origin_y, span)`.
    #[allow(clippy::too_many_arguments)]
    pub fn render_viewport(
        &mut self,
        def: &AvatarDefinition,
        options: &RenderOptions,
        material: Material,
        pixels: u32,
        origin_x: f64,
        origin_y: f64,
        span: f64,
    ) -> Result<RenderedAvatar, String> {
        let pm = self.render_pixmap(def, options, material, pixels, origin_x, origin_y, span)?;
        let data = pm.data().to_vec();
        self.pixmap_scratch = Some(pm);
        Ok(RenderedAvatar { width: pixels, height: pixels, data })
    }

    /// Render premultiplied RGBA straight into `out` (`pixels * pixels * 4` bytes) with no per-frame allocation.
    pub fn render_into(
        &mut self,
        def: &AvatarDefinition,
        options: &RenderOptions,
        material: Material,
        pixels: u32,
        out: &mut [u8],
    ) -> Result<(), String> {
        let pm = self.render_pixmap(def, options, material, pixels, 0.0, 0.0, 100.0)?;
        let result = if out.len() == pm.data().len() {
            out.copy_from_slice(pm.data());
            Ok(())
        } else {
            Err("incorrect pixel buffer size".into())
        };
        self.pixmap_scratch = Some(pm);
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn render_pixmap(
        &mut self,
        def: &AvatarDefinition,
        options: &RenderOptions,
        material: Material,
        pixels: u32,
        origin_x: f64,
        origin_y: f64,
        span: f64,
    ) -> Result<Pixmap, String> {
        let scale = pixels as f64 / span;
        let off_x = origin_x * scale;
        let off_y = origin_y * scale;
        if material == Material::Soft && options.depth != Some(0.0) {
            return self.render_soft_frame(&def.body.path, options, |o| avatar_frame(def, o), pixels, scale, off_x, off_y);
        }
        let frame = avatar_frame(def, options)?;
        if material == Material::Flat || options.depth == Some(0.0) {
            return Ok(self.composite_frame(&frame, Material::Flat, None, None, pixels, scale, off_x, off_y));
        }

        let prepared = PreparedAvatar::new(def, options.depth)?;
        let (volume, surface_id) = prepared.surface(options.detail);
        let paint = prepared.paint(&frame);
        let coat = if frame.surface.scale > 0.001 {
            self.render_material_shape(
                material,
                surface_id,
                &MaterialShape::Volume(volume),
                frame.surface.view,
                &frame.color,
                &frame.ink,
                &frame.surface.eyes,
                paint.as_ref(),
                scale,
            )
        } else {
            None
        };
        Ok(self.composite_frame(&frame, material, coat.as_ref(), None, pixels, scale, off_x, off_y))
    }

    #[allow(clippy::too_many_arguments)]
    fn composite_frame(
        &mut self,
        frame: &AvatarFrame,
        material: Material,
        coat: Option<&RenderedMaterial>,
        soft: Option<&CachedSoftSprite>,
        pixels: u32,
        scale: f64,
        off_x: f64,
        off_y: f64,
    ) -> Pixmap {
        self.ensure_cached_paths(frame);
        let mut pixmap = self.take_clean_pixmap(pixels);
        let fill_color = hex_to_sk_color(&frame.color, DEFAULT_COLOR);
        let ink_color = hex_to_sk_color(&frame.ink, DEFAULT_EYE_COLOR);

        struct PathMeta<'a> {
            d: &'a str,
            box_: Box2D,
            round: bool,
            rule: FillRule,
        }

        let mut path_meta: HashMap<&str, PathMeta<'_>> = HashMap::with_capacity(frame.paths.len());
        for fp in &frame.paths {
            let rule = if fp.even_odd {
                FillRule::EvenOdd
            } else {
                FillRule::Winding
            };
            path_meta.insert(
                &fp.id,
                PathMeta {
                    d: &fp.d,
                    box_: fp.box_,
                    round: fp.round,
                    rule,
                },
            );
        }

        let mut fill_paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        fill_paint.set_color(fill_color);

        let mut coat_painted = false;
        let mut soft_painted = false;
        for shape in &frame.shapes {
            match shape {
                FrameShape::Slice { key, path, matrix } => {
                    let m = mat_mul(frame.root, *matrix);
                    let tf = matrix_to_skia(m, scale, off_x, off_y);
                    let Some(meta) = path_meta.get(path.as_str()) else {
                        continue;
                    };
                    if key.starts_with("mark-") {
                        let drew = self.draw_material_mark(
                            &mut pixmap,
                            material,
                            meta.d,
                            meta.box_,
                            meta.round,
                            scale,
                            &frame.color,
                            tf,
                        );
                        if !drew
                            && let Some((_, Some(sk_path))) = self.path_cache.get(path.as_str())
                        {
                            pixmap.fill_path(sk_path, &fill_paint, meta.rule, tf, None);
                        }
                    } else if let Some(sprite) = soft {
                        // The sprite takes the place of the slice stack, under the root's motion.
                        if !soft_painted {
                            soft_painted = true;
                            let body_tf = matrix_to_skia(mat_mul(frame.root, frame.body_matrix), scale, off_x, off_y);
                            draw_rgba_rect(&mut pixmap, &sprite.premultiplied, sprite.size, 0.0, 0.0, 100.0, 100.0, body_tf);
                        }
                    } else if let Some(c) = coat {
                        if !coat_painted {
                            coat_painted = true;
                            let root_tf = matrix_to_skia(frame.root, scale, off_x, off_y);
                            let radius = c.radius * frame.surface.scale;
                            draw_rgba_rect(
                                &mut pixmap,
                                &c.rgba,
                                c.size,
                                c.cx - radius,
                                c.cy - radius,
                                2.0 * radius,
                                2.0 * radius,
                                root_tf,
                            );
                        }
                    } else if let Some((_, Some(sk_path))) = self.path_cache.get(path.as_str()) {
                        pixmap.fill_path(sk_path, &fill_paint, meta.rule, tf, None);
                    }
                }
                FrameShape::Eye { matrix, mark, .. } => {
                    if coat.is_some() {
                        continue;
                    }
                    let m = mat_mul(frame.root, *matrix);
                    let tf = matrix_to_skia(m, scale, off_x, off_y);
                    paint_eye_on_pixmap(&mut pixmap, mark, ink_color, tf);
                }
                FrameShape::Paint { matrix, loops, fill, .. } => {
                    // The GPU materials have painted them already.
                    if coat.is_some() {
                        continue;
                    }
                    let m = mat_mul(frame.root, *matrix);
                    let tf = matrix_to_skia(m, scale, off_x, off_y);
                    paint_loops_on_pixmap(&mut pixmap, loops, fill, tf);
                }
                FrameShape::Ribbon { d, matrix, gradient, points, .. } => {
                    let m = mat_mul(frame.root, *matrix);
                    let tf = matrix_to_skia(m, scale, off_x, off_y);
                    paint_ribbon_on_pixmap(&mut pixmap, d, points, gradient, tf);
                }
            }
        }
        pixmap
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_material_mark(
        &mut self,
        pixmap: &mut Pixmap,
        material: Material,
        d: &str,
        box_: Box2D,
        round: bool,
        scale: f64,
        color: &str,
        tf: Transform,
    ) -> bool {
        if material == Material::Flat {
            return false;
        }
        if material == Material::Soft {
            let Some((sprite, area)) = self.cached_soft_mark(d, box_, round, color) else {
                return false;
            };
            draw_rgba_rect(pixmap, &sprite.premultiplied, sprite.size, area.x, area.y, area.w, area.h, tf);
            return true;
        }
        const RADIUS: f64 = 12.0;
        const HEADROOM: f64 = 1.12;
        const CENTRE: f64 = 50.0;
        const FIT: f64 = 84.0;
        let front = view_basis(0.0, 0.0);

        if round {
            let aspect = ((1000.0 * box_.h) / box_.w + 0.5).floor() / 1000.0;
            let half_h = RADIUS * aspect;
            let cap = Capsule {
                radius: RADIUS,
                bounds: Bounds {
                    min_x: -RADIUS,
                    max_x: RADIUS,
                    min_y: -half_h,
                    max_y: half_h,
                },
            };
            let unit = box_.w / (2.0 * RADIUS);
            let density = (2.0f64.powf((HEADROOM * scale * unit).log2().ceil())).clamp(0.5, 8.0);
            let key = format!("cap|{aspect}|{density}");
            let Some(img) = self.render_material_shape(
                material,
                &key,
                &MaterialShape::Capsule(cap),
                front,
                color,
                color,
                &[],
                None,
                density,
            ) else {
                return false;
            };
            let r = img.radius * unit;
            draw_rgba_rect(pixmap, &img.rgba, img.size, -r, -r, 2.0 * r, 2.0 * r, tf);
            true
        } else {
            let cache_key = format!("{d}|{}|{}|{}|{}", box_.x, box_.y, box_.w, box_.h);
            if self.mark_cache.len() >= 64 && !self.mark_cache.contains_key(&cache_key) {
                self.mark_cache.clear();
            }
            let Some(mark) = self
                .mark_cache
                .entry(cache_key)
                .or_insert_with(|| build_mark_outline_volume(d, box_, RADIUS, CENTRE, FIT).map(Arc::new))
                .clone()
            else {
                return false;
            };
            let (vol, m_scale, cx, cy, m_key) = &*mark;
            let (m_scale, cx, cy) = (*m_scale, *cx, *cy);
            let density =
                (2.0f64.powf(((HEADROOM * scale) / m_scale).log2().ceil())).clamp(0.5, 8.0);
            let Some(img) = self.render_material_shape(
                material,
                m_key,
                &MaterialShape::Volume(vol),
                front,
                color,
                color,
                &[],
                None,
                density,
            ) else {
                return false;
            };
            let r = img.radius / m_scale;
            let dx = cx + (img.cx - CENTRE) / m_scale - r;
            let dy = cy + (img.cy - CENTRE) / m_scale - r;
            draw_rgba_rect(pixmap, &img.rgba, img.size, dx, dy, 2.0 * r, 2.0 * r, tf);
            true
        }
    }
}

impl Default for AvatarRenderer {
    fn default() -> Self {
        Self::new()
    }
}

fn build_mark_outline_volume(
    d: &str,
    box_: Box2D,
    radius: f64,
    centre: f64,
    fit_max: f64,
) -> Option<(Volume, f64, f64, f64, String)> {
    let segs = parse_path(d, false).ok()?;
    let cx = box_.x + box_.w / 2.0;
    let cy = box_.y + box_.h / 2.0;
    let moved = |s: f64| place_path(&segs, [cx, cy], s, [centre, centre]);
    let fit = fit_max / box_.w.max(box_.h);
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
    let area = filled_area(&polys, bot_mascot_core::path::bounds(&polys)) as f64;
    let stroke = (2.0 * area) / round;
    let scale = fit * (1.0f64).min((2.0 * radius) / stroke);
    if !(stroke > 0.0 && scale.is_finite()) {
        return None;
    }
    let key = serialize_path(&moved(scale));
    let def = AvatarDefinition {
        version: 1,
        id: "mark".into(),
        name: "mark".into(),
        body: AvatarBody { path: key.clone() },
        eyes: AvatarEyes { x: centre, y: centre, spacing: 10.0, scale: 1.0 },
        details: Default::default(),
    };
    let body = analyze_body(&key, false).ok()?;
    let vol = build_volume(&def, 1.0, Some(&body));
    Some((vol, scale, cx, cy, format!("mark|{key}")))
}

#[allow(clippy::too_many_arguments)]
fn draw_rgba_rect(
    dst: &mut Pixmap,
    src_rgba: &[u8],
    src_size: u32,
    dx: f64,
    dy: f64,
    dw: f64,
    dh: f64,
    base_tf: Transform,
) {
    if src_size == 0 {
        return;
    }
    let sx = (dw / src_size as f64) as f32;
    let sy = (dh / src_size as f64) as f32;
    let img_tf = Transform::from_translate(dx as f32, dy as f32).pre_scale(sx, sy);
    crate::blit::blit_bilinear(dst, src_rgba, src_size, base_tf.pre_concat(img_tf));
}
