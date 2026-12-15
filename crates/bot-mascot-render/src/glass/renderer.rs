//! wgpu ray-marched glass renderer. Matches Open Bot Avatar's dom/glass/renderer.ts.

use crate::fluffy::renderer::{align_to, read_buffer_rgba, RenderedMaterial};
use crate::glass::sdf::{bake_volume_3d_with, SdfOptions, GRID_HI, GRID_LO};
use crate::shape::MaterialShape;
use crate::socket::{exposed_height, socket_key, socket_region, socket_tile, SOCKET_TILE};
use bot_mascot_core::color::{parse_hex, Rgb};
use bot_mascot_core::{SurfaceEye, ViewBasis, DEFAULT_COLOR, DEFAULT_EYE_COLOR};
use bytemuck::{Pod, Zeroable};
use std::collections::HashMap;

const MAX_PIXELS: u32 = 1024;
const MIN_PIXELS: u32 = 32;
const GLASS_REACH: f64 = 4.0;

/// Which ray-marched look a [`GlassRenderer`] draws. Both share the SDF bake, bind layout,
/// uniforms and eye-socket tiles; only the shader and the SDF tuning differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlassStyle {
    Glass,
    Metal,
}

impl GlassStyle {
    fn shader(self) -> (&'static str, &'static str) {
        match self {
            GlassStyle::Glass => ("glass.wgsl", include_str!("glass.wgsl")),
            GlassStyle::Metal => ("metal.wgsl", include_str!("metal.wgsl")),
        }
    }

    /// Metal: crisp machined bevels, tight weld fillets and a subtle convex crown.
    pub fn sdf_options(self) -> SdfOptions {
        match self {
            GlassStyle::Glass => SdfOptions::default(),
            GlassStyle::Metal => SdfOptions {
                join_k: 0.78,
                bevel_smooth: 0.20,
                crown_slope: 0.075,
                dome_height: 0.22,
                smooth_passes: 2,
                smooth_weight: 0.11,
            },
        }
    }
}
const SOCKET_RISE: f64 = 0.8;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct GlassUniforms {
    view_col0: [f32; 4],
    view_col1: [f32; 4],
    view_col2: [f32; 4],
    box_min_radius: [f32; 4],
    box_span_halfd: [f32; 4],
    pivot_bottomy: [f32; 4],
    voxel_pix_cap: [f32; 4],
    capsule_dims: [f32; 4],
    color_pad: [f32; 4],
    ink_pad: [f32; 4],
    eye_region0: [f32; 4],
    eye_region1: [f32; 4],
    eye_size: [f32; 4],
}

struct BakedGlass {
    bind_group: wgpu::BindGroup,
    grid_xy: usize,
    box_min: [f32; 3],
    box_span: [f32; 3],
    voxel_step: [f32; 2],
    cx: f64,
    cy: f64,
    bottom_y: f64,
    radius: f64,
    half_depth: f64,
    capsule: bool,
    capsule_dims: [f32; 2],
}

struct CachedGlassTarget {
    pixels: u32,
    bytes_per_row: u32,
    target_tex: wgpu::Texture,
    target_view: wgpu::TextureView,
    readback_buf: wgpu::Buffer,
}

pub struct GlassRenderer {
    pipeline: wgpu::RenderPipeline,
    bgl: wgpu::BindGroupLayout,
    uniform_buf: wgpu::Buffer,
    eye_tex: wgpu::Texture,
    eye_view: wgpu::TextureView,
    dummy_view: wgpu::TextureView,
    linear_sampler: wgpu::Sampler,
    shapes: HashMap<String, BakedGlass>,
    socket_tiles: HashMap<String, Vec<u8>>,
    uploaded_contours: [String; 2],
    target: Option<CachedGlassTarget>,
    style: GlassStyle,
}

impl GlassRenderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        Self::with_style(device, queue, GlassStyle::Glass)
    }

    pub fn with_style(device: &wgpu::Device, queue: &wgpu::Queue, style: GlassStyle) -> Self {
        let (label, source) = style.shader();
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("glass_uniforms"),
            size: std::mem::size_of::<GlassUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let linear_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("glass_linear"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let eye_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("glass_eye_field"),
            size: wgpu::Extent3d {
                width: 2 * SOCKET_TILE,
                height: SOCKET_TILE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let eye_view = eye_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let dummy_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("glass_dummy_3d"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::R16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &dummy_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[0u8, 0u8],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(2),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let dummy_view = dummy_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("glass_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("glass_layout"),
            bind_group_layouts: &[&bgl],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("glass_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });

        Self {
            pipeline,
            bgl,
            uniform_buf,
            eye_tex,
            eye_view,
            dummy_view,
            linear_sampler,
            shapes: HashMap::new(),
            socket_tiles: HashMap::new(),
            uploaded_contours: [String::new(), String::new()],
            target: None,
            style,
        }
    }

    fn ensure_target(&mut self, device: &wgpu::Device, pixels: u32) -> &CachedGlassTarget {
        if self.target.as_ref().is_none_or(|t| t.pixels != pixels) {
            let target_tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("glass_target"),
                size: wgpu::Extent3d {
                    width: pixels,
                    height: pixels,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let target_view = target_tex.create_view(&wgpu::TextureViewDescriptor::default());
            let bytes_per_row = align_to(pixels * 4, wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
            let readback_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("glass_readback"),
                size: (bytes_per_row * pixels) as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            self.target = Some(CachedGlassTarget {
                pixels,
                bytes_per_row,
                target_tex,
                target_view,
                readback_buf,
            });
        }
        self.target.as_ref().unwrap()
    }

    fn ensure_shape(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        shape_key: &str,
        shape: &MaterialShape<'_>,
        want_hi: bool,
    ) {
        if let Some(existing) = self.shapes.get(shape_key)
            && (!want_hi || existing.grid_xy >= GRID_HI.0 || existing.capsule)
        {
            return;
        }
        if self.shapes.len() >= 16 {
            self.shapes.clear();
        }
        let b = shape.bounds();
        let rx = (b.max_x - b.min_x) / 2.0;
        let ry = (b.max_y - b.min_y) / 2.0;
        let cx = b.min_x + rx;
        let cy = b.min_y + ry;

        let baked = match shape {
            MaterialShape::Capsule(cap) => {
                let rz = cap.radius;
                let radius = ((rx * rx + ry * ry + rz * rz).sqrt() + GLASS_REACH).ceil();
                let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("glass_cap_bg"),
                    layout: &self.bgl,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: self.uniform_buf.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&self.dummy_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::TextureView(&self.eye_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::Sampler(&self.linear_sampler),
                        },
                    ],
                });
                BakedGlass {
                    bind_group,
                    grid_xy: 1,
                    box_min: [0.0, 0.0, 0.0],
                    box_span: [1.0, 1.0, 1.0],
                    voxel_step: [1.0, 1.0],
                    cx,
                    cy,
                    bottom_y: b.max_y,
                    radius,
                    half_depth: rz,
                    capsule: true,
                    capsule_dims: [cap.radius as f32, (b.max_y - cap.radius).max(0.0) as f32],
                }
            }
            MaterialShape::Volume(vol) => {
                let (nxy, nz) = if want_hi { GRID_HI } else { GRID_LO };
                let sdf = bake_volume_3d_with(vol, nxy, nz, &self.style.sdf_options());
                let radius =
                    ((rx * rx + ry * ry + sdf.half_depth * sdf.half_depth).sqrt() + GLASS_REACH)
                        .ceil();
                let tex = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("glass_sdf_3d"),
                    size: wgpu::Extent3d {
                        width: nxy as u32,
                        height: nxy as u32,
                        depth_or_array_layers: nz as u32,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D3,
                    format: wgpu::TextureFormat::R16Float,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &tex,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    bytemuck::cast_slice(&sdf.data_f16),
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some((nxy * 2) as u32),
                        rows_per_image: Some(nxy as u32),
                    },
                    wgpu::Extent3d {
                        width: nxy as u32,
                        height: nxy as u32,
                        depth_or_array_layers: nz as u32,
                    },
                );
                let vol_view = tex.create_view(&wgpu::TextureViewDescriptor::default());
                let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("glass_vol_bg"),
                    layout: &self.bgl,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: self.uniform_buf.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&vol_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::TextureView(&self.eye_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::Sampler(&self.linear_sampler),
                        },
                    ],
                });
                BakedGlass {
                    bind_group,
                    grid_xy: nxy,
                    box_min: sdf.box_min,
                    box_span: sdf.box_span,
                    voxel_step: sdf.voxel_step,
                    cx,
                    cy,
                    bottom_y: sdf.bottom_y,
                    radius,
                    half_depth: sdf.half_depth,
                    capsule: false,
                    capsule_dims: [0.0, 0.0],
                }
            }
        };
        self.shapes.insert(shape_key.to_string(), baked);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_to_rgba(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        shape_key: &str,
        shape: &MaterialShape<'_>,
        view: ViewBasis,
        color_hex: &str,
        ink_hex: &str,
        eyes: &[SurfaceEye],
        scale: f64,
    ) -> RenderedMaterial {
        self.ensure_shape(device, queue, shape_key, shape, scale >= 1.4);

        let eye_z = shape.eye_z();
        let mut eye_regions = [[0.0f32; 4]; 2];
        let mut eye_size = [0.0f32; 4];
        for (slot, eye) in eyes.iter().take(2).enumerate() {
            let region = socket_region(&eye.mark);
            let ez = eye_z.get(slot).copied().unwrap_or(0.0);
            eye_regions[slot] = [
                (region.cx + eye.dx) as f32,
                (region.cy + eye.dy) as f32,
                region.span as f32,
                (ez + SOCKET_RISE) as f32,
            ];
            eye_size[slot * 2] = region.w as f32;
            eye_size[slot * 2 + 1] = (region.h * exposed_height(region.w, region.h)) as f32;
            let key = socket_key(&eye.mark);
            if self.uploaded_contours[slot] != key {
                let tile = self
                    .socket_tiles
                    .entry(key.clone())
                    .or_insert_with(|| socket_tile(&eye.mark));
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &self.eye_tex,
                        mip_level: 0,
                        origin: wgpu::Origin3d {
                            x: slot as u32 * SOCKET_TILE,
                            y: 0,
                            z: 0,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    tile,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(SOCKET_TILE),
                        rows_per_image: Some(SOCKET_TILE),
                    },
                    wgpu::Extent3d {
                        width: SOCKET_TILE,
                        height: SOCKET_TILE,
                        depth_or_array_layers: 1,
                    },
                );
                self.uploaded_contours[slot] = key;
            }
        }

        let rgb: Rgb = parse_hex(color_hex)
            .or_else(|| parse_hex(DEFAULT_COLOR))
            .unwrap();
        let ink_rgb: Rgb = parse_hex(ink_hex)
            .or_else(|| parse_hex(DEFAULT_EYE_COLOR))
            .unwrap();

        let (pixels, cx, cy, radius) = {
            let baked = &self.shapes[shape_key];
            let pixels = ((2.0 * baked.radius * scale).ceil() as u32).clamp(MIN_PIXELS, MAX_PIXELS);
            let uniforms = GlassUniforms {
                view_col0: [view.c_y as f32, (view.s_y * view.s_p) as f32, (-view.s_y * view.c_p) as f32, 0.0],
                view_col1: [0.0, view.c_p as f32, view.s_p as f32, 0.0],
                view_col2: [view.s_y as f32, (-view.c_y * view.s_p) as f32, view.facing as f32, 0.0],
                box_min_radius: [baked.box_min[0], baked.box_min[1], baked.box_min[2], baked.radius as f32],
                box_span_halfd: [baked.box_span[0], baked.box_span[1], baked.box_span[2], baked.half_depth as f32],
                pivot_bottomy: [baked.cx as f32, baked.cy as f32, 0.0, baked.bottom_y as f32],
                voxel_pix_cap: [
                    baked.voxel_step[0],
                    baked.voxel_step[1],
                    ((2.0 * baked.radius) / pixels as f64) as f32,
                    if baked.capsule { 1.0 } else { 0.0 },
                ],
                capsule_dims: [baked.capsule_dims[0], baked.capsule_dims[1], 0.0, 0.0],
                color_pad: [(rgb[0] / 255.0) as f32, (rgb[1] / 255.0) as f32, (rgb[2] / 255.0) as f32, 0.0],
                ink_pad: [(ink_rgb[0] / 255.0) as f32, (ink_rgb[1] / 255.0) as f32, (ink_rgb[2] / 255.0) as f32, 0.0],
                eye_region0: eye_regions[0],
                eye_region1: eye_regions[1],
                eye_size,
            };
            queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniforms));
            (pixels, baked.cx, baked.cy, baked.radius)
        };

        self.ensure_target(device, pixels);
        let tgt = self.target.as_ref().unwrap();
        let baked = &self.shapes[shape_key];
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("glass_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &tgt.target_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                ..Default::default()
            });
            rp.set_pipeline(&self.pipeline);
            rp.set_bind_group(0, &baked.bind_group, &[]);
            rp.draw(0..3, 0..1);
        }
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &tgt.target_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &tgt.readback_buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(tgt.bytes_per_row),
                    rows_per_image: Some(pixels),
                },
            },
            wgpu::Extent3d {
                width: pixels,
                height: pixels,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(Some(enc.finish()));

        let rgba = read_buffer_rgba(device, &tgt.readback_buf, pixels, tgt.bytes_per_row);
        RenderedMaterial {
            rgba,
            size: pixels,
            cx,
            cy,
            radius,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn render_to_rgba_async(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        shape_key: &str,
        shape: &MaterialShape<'_>,
        view: ViewBasis,
        color_hex: &str,
        ink_hex: &str,
        eyes: &[SurfaceEye],
        scale: f64,
    ) -> RenderedMaterial {
        self.ensure_shape(device, queue, shape_key, shape, scale >= 1.4);

        let eye_z = shape.eye_z();
        let mut eye_regions = [[0.0f32; 4]; 2];
        let mut eye_size = [0.0f32; 4];
        for (slot, eye) in eyes.iter().take(2).enumerate() {
            let region = socket_region(&eye.mark);
            let ez = eye_z.get(slot).copied().unwrap_or(0.0);
            eye_regions[slot] = [
                (region.cx + eye.dx) as f32,
                (region.cy + eye.dy) as f32,
                region.span as f32,
                (ez + SOCKET_RISE) as f32,
            ];
            eye_size[slot * 2] = region.w as f32;
            eye_size[slot * 2 + 1] = (region.h * exposed_height(region.w, region.h)) as f32;
            let key = socket_key(&eye.mark);
            if self.uploaded_contours[slot] != key {
                let tile = self
                    .socket_tiles
                    .entry(key.clone())
                    .or_insert_with(|| socket_tile(&eye.mark));
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &self.eye_tex,
                        mip_level: 0,
                        origin: wgpu::Origin3d { x: slot as u32 * SOCKET_TILE, y: 0, z: 0 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    tile,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(SOCKET_TILE),
                        rows_per_image: Some(SOCKET_TILE),
                    },
                    wgpu::Extent3d { width: SOCKET_TILE, height: SOCKET_TILE, depth_or_array_layers: 1 },
                );
                self.uploaded_contours[slot] = key;
            }
        }

        let rgb: Rgb = parse_hex(color_hex).or_else(|| parse_hex(DEFAULT_COLOR)).unwrap();
        let ink_rgb: Rgb = parse_hex(ink_hex).or_else(|| parse_hex(DEFAULT_EYE_COLOR)).unwrap();
        let (pixels, cx, cy, radius) = {
            let baked = &self.shapes[shape_key];
            let pixels = ((2.0 * baked.radius * scale).ceil() as u32).clamp(MIN_PIXELS, MAX_PIXELS);
            let uniforms = GlassUniforms {
                view_col0: [view.c_y as f32, (view.s_y * view.s_p) as f32, (-view.s_y * view.c_p) as f32, 0.0],
                view_col1: [0.0, view.c_p as f32, view.s_p as f32, 0.0],
                view_col2: [view.s_y as f32, (-view.c_y * view.s_p) as f32, view.facing as f32, 0.0],
                box_min_radius: [baked.box_min[0], baked.box_min[1], baked.box_min[2], baked.radius as f32],
                box_span_halfd: [baked.box_span[0], baked.box_span[1], baked.box_span[2], baked.half_depth as f32],
                pivot_bottomy: [baked.cx as f32, baked.cy as f32, 0.0, baked.bottom_y as f32],
                voxel_pix_cap: [baked.voxel_step[0], baked.voxel_step[1], ((2.0 * baked.radius) / pixels as f64) as f32, if baked.capsule { 1.0 } else { 0.0 }],
                capsule_dims: [baked.capsule_dims[0], baked.capsule_dims[1], 0.0, 0.0],
                color_pad: [(rgb[0] / 255.0) as f32, (rgb[1] / 255.0) as f32, (rgb[2] / 255.0) as f32, 0.0],
                ink_pad: [(ink_rgb[0] / 255.0) as f32, (ink_rgb[1] / 255.0) as f32, (ink_rgb[2] / 255.0) as f32, 0.0],
                eye_region0: eye_regions[0],
                eye_region1: eye_regions[1],
                eye_size,
            };
            queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniforms));
            (pixels, baked.cx, baked.cy, baked.radius)
        };

        self.ensure_target(device, pixels);
        let tgt = self.target.as_ref().unwrap();
        let baked = &self.shapes[shape_key];
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("glass_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &tgt.target_view,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                ..Default::default()
            });
            rp.set_pipeline(&self.pipeline);
            rp.set_bind_group(0, &baked.bind_group, &[]);
            rp.draw(0..3, 0..1);
        }
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &tgt.target_tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo {
                buffer: &tgt.readback_buf,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(tgt.bytes_per_row), rows_per_image: Some(pixels) },
            },
            wgpu::Extent3d { width: pixels, height: pixels, depth_or_array_layers: 1 },
        );
        queue.submit(Some(enc.finish()));
        let rgba = crate::fluffy::renderer::read_buffer_rgba_async(device, &tgt.readback_buf, pixels, tgt.bytes_per_row).await;
        RenderedMaterial { rgba, size: pixels, cx, cy, radius }
    }
}
