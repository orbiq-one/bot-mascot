use crate::flat::{
    hex_to_sk_color, matrix_to_skia, paint_eye_on_pixmap_mut, paint_loops_on_pixmap_mut,
    paint_ribbon_on_pixmap_mut, svg_path_to_skia,
};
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
    FillRule, Paint, Path, Pixmap, PixmapMut, Transform,
};

struct CachedSoftSprite {
    size: u32,
    premultiplied: Vec<u8>,
    bounds: [u32; 4],
}

#[derive(PartialEq, Eq)]
struct FlatBodyKey {
    path_id: String,
    color: String,
    ink: String,
    pixels: u32,
    view: [i32; 4],
    body_scale: i32,
    details: Option<[i32; 2]>,
    paint_count: usize,
}

struct CachedFlatBody {
    key: FlatBodyKey,
    pixmap: Pixmap,
    bounds: [u32; 4],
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
    flat_body_cache: Option<CachedFlatBody>,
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
            flat_body_cache: None,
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
            flat_body_cache: None,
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
        let premultiplied = sprite.premultiplied();
        let size = sprite.size as u32;
        let bounds = crate::blit::alpha_bounds(&premultiplied, size);
        let cached = Arc::new(CachedSoftSprite {
            size,
            premultiplied,
            bounds,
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

    /// Render a pre-prepared avatar directly into `out` (`pixels * pixels * 4` bytes, premultiplied RGBA8).
    /// Uses `live_frame` with the target pixel size for slice culling and writes directly into `out`
    /// without an intermediate pixmap copy.
    pub fn render_prepared_into(
        &mut self,
        prepared: &PreparedAvatar,
        options: &RenderOptions,
        material: Material,
        pixels: u32,
        out: &mut [u8],
    ) -> Result<(), String> {
        let expected = (pixels as usize)
            .checked_mul(pixels as usize)
            .and_then(|n| n.checked_mul(4))
            .ok_or_else(|| "pixel buffer size overflow".to_string())?;
        if out.len() != expected {
            return Err("incorrect pixel buffer size".into());
        }
        out.fill(0);
        let mut live_opts = options.clone();
        if live_opts.size.is_none() {
            live_opts.size = Some(pixels as f64);
        }
        let scale = pixels as f64 / 100.0;
        if material == Material::Soft && live_opts.depth != Some(0.0) {
            live_opts.view = Some(bot_mascot_core::ViewRotation { yaw: 0.0, pitch: 0.0 });
            let frame = prepared.live_frame(&live_opts);
            let soft = self.cached_soft_sprite(&prepared.definition().body.path, &frame.color);
            let mat = if soft.is_some() { Material::Soft } else { Material::Flat };
            let mut pm = PixmapMut::from_bytes(out, pixels, pixels)
                .ok_or_else(|| "invalid pixmap size".to_string())?;
            self.composite_frame_into(&mut pm, &frame, mat, None, soft.as_deref(), scale, 0.0, 0.0);
            return Ok(());
        }
        let frame = prepared.live_frame(&live_opts);
        if material == Material::Flat || live_opts.depth == Some(0.0) {
            let mut pm = PixmapMut::from_bytes(out, pixels, pixels)
                .ok_or_else(|| "invalid pixmap size".to_string())?;
            self.composite_frame_into(&mut pm, &frame, Material::Flat, None, None, scale, 0.0, 0.0);
            return Ok(());
        }

        let (volume, surface_id) = prepared.surface(live_opts.detail);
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
        let mut pm = PixmapMut::from_bytes(out, pixels, pixels)
            .ok_or_else(|| "invalid pixmap size".to_string())?;
        self.composite_frame_into(&mut pm, &frame, material, coat.as_ref(), None, scale, 0.0, 0.0);
        Ok(())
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
        let mut pixmap = self.take_clean_pixmap(pixels);
        self.composite_frame_into(
            &mut pixmap.as_mut(),
            frame,
            material,
            coat,
            soft,
            scale,
            off_x,
            off_y,
        );
        pixmap
    }

    #[allow(clippy::too_many_arguments)]
    fn composite_frame_into(
        &mut self,
        pixmap: &mut PixmapMut<'_>,
        frame: &AvatarFrame,
        material: Material,
        coat: Option<&RenderedMaterial>,
        soft: Option<&CachedSoftSprite>,
        scale: f64,
        off_x: f64,
        off_y: f64,
    ) {
        let pixels = pixmap.width();
        let can_cache_flat = material == Material::Flat
            && coat.is_none()
            && soft.is_none()
            && off_x == 0.0
            && off_y == 0.0
            && pixels == pixmap.height()
            && (scale - pixels as f64 / 100.0).abs() < 1e-6;

        let flat_body_key = if can_cache_flat {
            flat_body_key(frame, pixels)
        } else {
            None
        };

        if let Some(key) = flat_body_key {
            let needs_bake = match &self.flat_body_cache {
                Some(cached) => cached.key != key,
                None => true,
            };
            if needs_bake {
                self.ensure_cached_paths(frame);
                let fill_color = hex_to_sk_color(&frame.color, DEFAULT_COLOR);
                let mut fill_paint = Paint {
                    anti_alias: true,
                    ..Default::default()
                };
                fill_paint.set_color(fill_color);
                let mut body_pm = match self.flat_body_cache.take() {
                    Some(mut old) if old.pixmap.width() == pixels && old.pixmap.height() == pixels => {
                        old.pixmap.data_mut().fill(0);
                        old.pixmap
                    }
                    _ => Pixmap::new(pixels, pixels).expect("valid pixmap size"),
                };
                let mut body_mut = body_pm.as_mut();
                for shape in &frame.shapes {
                    match shape {
                        FrameShape::Slice { key: skey, path, matrix } if !skey.starts_with("mark-") => {
                            let Some(fp) = frame.paths.iter().find(|fp| fp.id == *path) else {
                                continue;
                            };
                            let rule = if fp.even_odd {
                                FillRule::EvenOdd
                            } else {
                                FillRule::Winding
                            };
                            if let Some((_, Some(sk_path))) = self.path_cache.get(path.as_str()) {
                                let tf = matrix_to_skia(*matrix, scale, 0.0, 0.0);
                                body_mut.fill_path(sk_path, &fill_paint, rule, tf, None);
                            }
                        }
                        FrameShape::Paint { matrix, loops, fill, .. } => {
                            let tf = matrix_to_skia(*matrix, scale, 0.0, 0.0);
                            paint_loops_on_pixmap_mut(&mut body_mut, loops, fill, tf);
                        }
                        _ => {}
                    }
                }
                let bounds = crate::blit::alpha_bounds(body_pm.data(), pixels);
                self.flat_body_cache = Some(CachedFlatBody {
                    key,
                    pixmap: body_pm,
                    bounds,
                });
            }

            let fill_color = hex_to_sk_color(&frame.color, DEFAULT_COLOR);
            let ink_color = hex_to_sk_color(&frame.ink, DEFAULT_EYE_COLOR);
            let mut fill_paint = Paint {
                anti_alias: true,
                ..Default::default()
            };
            fill_paint.set_color(fill_color);

            let mut body_painted = false;
            let mut drew_any = false;
            for shape in &frame.shapes {
                match shape {
                    FrameShape::Slice { key: skey, path, matrix } => {
                        if skey.starts_with("mark-") {
                            let m = mat_mul(frame.root, *matrix);
                            let tf = matrix_to_skia(m, scale, 0.0, 0.0);
                            if let Some(fp) = frame.paths.iter().find(|fp| fp.id == *path) {
                                let rule = if fp.even_odd {
                                    FillRule::EvenOdd
                                } else {
                                    FillRule::Winding
                                };
                                if !self.path_cache.contains_key(path.as_str()) {
                                    let parsed = svg_path_to_skia(&fp.d);
                                    self.path_cache.insert(fp.id.clone(), (fp.d.clone(), parsed));
                                }
                                if let Some((_, Some(sk_path))) = self.path_cache.get(path.as_str()) {
                                    pixmap.fill_path(sk_path, &fill_paint, rule, tf, None);
                                    drew_any = true;
                                }
                            }
                        } else if !body_painted {
                            body_painted = true;
                            if let Some(cached) = &self.flat_body_cache {
                                let root_tf = matrix_to_skia(frame.root, scale, 0.0, 0.0);
                                draw_rgba_rect_bounded(
                                    pixmap,
                                    cached.pixmap.data(),
                                    pixels,
                                    cached.bounds,
                                    0.0,
                                    0.0,
                                    100.0,
                                    100.0,
                                    root_tf,
                                    !drew_any,
                                );
                                drew_any = true;
                            }
                        }
                    }
                    FrameShape::Paint { .. } => {
                        if !body_painted {
                            body_painted = true;
                            if let Some(cached) = &self.flat_body_cache {
                                let root_tf = matrix_to_skia(frame.root, scale, 0.0, 0.0);
                                draw_rgba_rect_bounded(
                                    pixmap,
                                    cached.pixmap.data(),
                                    pixels,
                                    cached.bounds,
                                    0.0,
                                    0.0,
                                    100.0,
                                    100.0,
                                    root_tf,
                                    !drew_any,
                                );
                                drew_any = true;
                            }
                        }
                    }
                    FrameShape::Eye { matrix, mark, .. } => {
                        let m = mat_mul(frame.root, *matrix);
                        let tf = matrix_to_skia(m, scale, 0.0, 0.0);
                        paint_eye_on_pixmap_mut(pixmap, mark, ink_color, tf);
                        drew_any = true;
                    }
                    FrameShape::Ribbon { d, matrix, gradient, points, .. } => {
                        let m = mat_mul(frame.root, *matrix);
                        let tf = matrix_to_skia(m, scale, 0.0, 0.0);
                        paint_ribbon_on_pixmap_mut(pixmap, d, points, gradient, tf);
                        drew_any = true;
                    }
                }
            }
            return;
        }

        if coat.is_none() && soft.is_none() {
            self.ensure_cached_paths(frame);
        }
        let fill_color = hex_to_sk_color(&frame.color, DEFAULT_COLOR);
        let ink_color = hex_to_sk_color(&frame.ink, DEFAULT_EYE_COLOR);

        let mut fill_paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        fill_paint.set_color(fill_color);

        let mut coat_painted = false;
        let mut soft_painted = false;
        let mut drew_any = false;
        for shape in &frame.shapes {
            match shape {
                FrameShape::Slice { key, path, matrix } => {
                    let m = mat_mul(frame.root, *matrix);
                    let tf = matrix_to_skia(m, scale, off_x, off_y);
                    let Some(fp) = frame.paths.iter().find(|fp| fp.id == *path) else {
                        continue;
                    };
                    let rule = if fp.even_odd {
                        FillRule::EvenOdd
                    } else {
                        FillRule::Winding
                    };
                    if key.starts_with("mark-") {
                        let drew = self.draw_material_mark(
                            pixmap,
                            material,
                            &fp.d,
                            fp.box_,
                            fp.round,
                            scale,
                            &frame.color,
                            tf,
                        );
                        if !drew {
                            if !self.path_cache.contains_key(path.as_str()) {
                                let parsed = svg_path_to_skia(&fp.d);
                                self.path_cache.insert(fp.id.clone(), (fp.d.clone(), parsed));
                            }
                            if let Some((_, Some(sk_path))) = self.path_cache.get(path.as_str()) {
                                pixmap.fill_path(sk_path, &fill_paint, rule, tf, None);
                            }
                        }
                        drew_any = true;
                    } else if let Some(sprite) = soft {
                        // The sprite takes the place of the slice stack, under the root's motion.
                        if !soft_painted {
                            soft_painted = true;
                            let body_tf = matrix_to_skia(mat_mul(frame.root, frame.body_matrix), scale, off_x, off_y);
                            draw_rgba_rect_bounded(
                                pixmap,
                                &sprite.premultiplied,
                                sprite.size,
                                sprite.bounds,
                                0.0,
                                0.0,
                                100.0,
                                100.0,
                                body_tf,
                                !drew_any,
                            );
                            drew_any = true;
                        }
                    } else if let Some(c) = coat {
                        if !coat_painted {
                            coat_painted = true;
                            let root_tf = matrix_to_skia(frame.root, scale, off_x, off_y);
                            let radius = c.radius * frame.surface.scale;
                            draw_rgba_rect_bounded(
                                pixmap,
                                &c.rgba,
                                c.size,
                                [0, 0, c.size, c.size],
                                c.cx - radius,
                                c.cy - radius,
                                2.0 * radius,
                                2.0 * radius,
                                root_tf,
                                !drew_any,
                            );
                            drew_any = true;
                        }
                    } else if let Some((_, Some(sk_path))) = self.path_cache.get(path.as_str()) {
                        pixmap.fill_path(sk_path, &fill_paint, rule, tf, None);
                        drew_any = true;
                    }
                }
                FrameShape::Eye { matrix, mark, .. } => {
                    if coat.is_some() {
                        continue;
                    }
                    let m = mat_mul(frame.root, *matrix);
                    let tf = matrix_to_skia(m, scale, off_x, off_y);
                    paint_eye_on_pixmap_mut(pixmap, mark, ink_color, tf);
                    drew_any = true;
                }
                FrameShape::Paint { matrix, loops, fill, .. } => {
                    // The GPU materials have painted them already.
                    if coat.is_some() {
                        continue;
                    }
                    let m = mat_mul(frame.root, *matrix);
                    let tf = matrix_to_skia(m, scale, off_x, off_y);
                    paint_loops_on_pixmap_mut(pixmap, loops, fill, tf);
                    drew_any = true;
                }
                FrameShape::Ribbon { d, matrix, gradient, points, .. } => {
                    let m = mat_mul(frame.root, *matrix);
                    let tf = matrix_to_skia(m, scale, off_x, off_y);
                    paint_ribbon_on_pixmap_mut(pixmap, d, points, gradient, tf);
                    drew_any = true;
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_material_mark(
        &mut self,
        pixmap: &mut PixmapMut<'_>,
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

fn flat_body_key(frame: &AvatarFrame, pixels: u32) -> Option<FlatBodyKey> {
    let mut path_id: Option<&str> = None;
    let mut paint_count = 0usize;
    for shape in &frame.shapes {
        match shape {
            FrameShape::Slice { key, path, .. } if !key.starts_with("mark-") => {
                if path_id.is_none() {
                    path_id = Some(path.as_str());
                }
            }
            FrameShape::Paint { .. } => paint_count += 1,
            _ => {}
        }
    }
    let path_id = path_id?;
    let v = frame.surface.view;
    let q40 = |x: f64| (x * 40.0).round() as i32;
    let q24 = |x: f64| (x * 24.0).round() as i32;
    Some(FlatBodyKey {
        path_id: path_id.to_string(),
        color: frame.color.clone(),
        ink: frame.ink.clone(),
        pixels,
        view: [q40(v.s_y), q40(v.c_y), q40(v.s_p), q40(v.c_p)],
        body_scale: q40(frame.body_matrix[0]),
        details: frame.surface.details.map(|[a, s]| [q24(a), q24(s)]),
        paint_count,
    })
}

#[allow(clippy::too_many_arguments)]
fn draw_rgba_rect(
    dst: &mut PixmapMut<'_>,
    src_rgba: &[u8],
    src_size: u32,
    dx: f64,
    dy: f64,
    dw: f64,
    dh: f64,
    base_tf: Transform,
) {
    draw_rgba_rect_bounded(
        dst,
        src_rgba,
        src_size,
        [0, 0, src_size, src_size],
        dx,
        dy,
        dw,
        dh,
        base_tf,
        false,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_rgba_rect_bounded(
    dst: &mut PixmapMut<'_>,
    src_rgba: &[u8],
    src_size: u32,
    src_rect: [u32; 4],
    dx: f64,
    dy: f64,
    dw: f64,
    dh: f64,
    base_tf: Transform,
    dst_empty: bool,
) {
    if src_size == 0 {
        return;
    }
    let sx = (dw / src_size as f64) as f32;
    let sy = (dh / src_size as f64) as f32;
    let img_tf = Transform::from_translate(dx as f32, dy as f32).pre_scale(sx, sy);
    crate::blit::blit_bilinear_rect(dst, src_rgba, src_size, src_rect, base_tf.pre_concat(img_tf), dst_empty);
}
