//! wgpu renderer for the fluffy material. Matches Open Bot Avatar's dom/fluffy/renderer.ts.

use crate::flat::fiber_tile_rgba;
use crate::fluffy::dye::{dye_ramp, DYE_RAMP_SIZE};
use crate::fluffy::mesh::{
    build_mesh, fluffy_detail, roots_in, IndexRange, MeshOptions, MESH_CELLS, ROOT_PASSES, STEP,
};
use crate::paint::{paint_lod, PaintTexture};
use crate::shape::MaterialShape;
use crate::socket::{exposed_height, socket_key, socket_region, socket_tile, SOCKET_TILE};
use bot_mascot_core::color::{parse_hex, Rgb};
use bot_mascot_core::{SurfaceEye, SurfacePaint, ViewBasis, DEFAULT_COLOR, DEFAULT_EYE_COLOR};
use bytemuck::{Pod, Zeroable};
use std::collections::HashMap;
use wgpu::util::DeviceExt;

const MAX_PIXELS: u32 = 1024;
const MIN_PIXELS: u32 = 32;
const PILE_REACH: f64 = 4.0;
const SOCKET_RISE: f64 = 0.8;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct FluffyUniforms {
    view_col0: [f32; 4],
    view_col1: [f32; 4],
    view_col2: [f32; 4],
    pivot_radius: [f32; 4],
    extent_shell: [f32; 4],
    color_strand: [f32; 4],
    ink_flags: [f32; 4],
    eye_region0: [f32; 4],
    eye_region1: [f32; 4],
    eye_size: [f32; 4],
    mouth: [f32; 4],
    mouth_open: [f32; 4],
    pass_info: [u32; 4],
}

/// How the fluffy renderer finishes the surface: a coat of fur, or the bare body lit as matte clay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FluffyFinish {
    #[default]
    Fluffy,
    Matte,
}

impl FluffyFinish {
    fn uniform(self) -> u32 {
        match self {
            FluffyFinish::Fluffy => 0,
            FluffyFinish::Matte => 1,
        }
    }
}

pub struct RenderedMaterial {
    pub rgba: Vec<u8>,
    pub size: u32,
    pub cx: f64,
    pub cy: f64,
    pub radius: f64,
}

struct GpuSurface {
    vertex_buf: wgpu::Buffer,
    index_buf: wgpu::Buffer,
    coarse: IndexRange,
    fine: IndexRange,
}

struct GpuGeometry {
    surfaces: HashMap<u32, GpuSurface>,
    roots_buf: wgpu::Buffer,
    strand_count: usize,
    cx: f64,
    cy: f64,
    extent: [f32; 3],
    radius: f64,
}

fn root_volume(side: usize) -> Vec<u8> {
    let mut roots = vec![0u8; side * side * side];
    let mut seed: u32 = 73021;
    for b in &mut roots {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        *b = (seed >> 24) as u8;
    }
    roots
}

pub(crate) fn downsample_rgba_2d(src: &[u8], w: u32, h: u32) -> (Vec<u8>, u32, u32) {
    let nw = (w / 2).max(1);
    let nh = (h / 2).max(1);
    let mut dst = vec![0u8; (nw * nh * 4) as usize];
    for y in 0..nh {
        for x in 0..nw {
            let sx = (x * 2).min(w - 1);
            let sy = (y * 2).min(h - 1);
            let sx1 = (sx + 1).min(w - 1);
            let sy1 = (sy + 1).min(h - 1);
            for c in 0..4 {
                let s = src[((sy * w + sx) * 4 + c) as usize] as u32
                    + src[((sy * w + sx1) * 4 + c) as usize] as u32
                    + src[((sy1 * w + sx) * 4 + c) as usize] as u32
                    + src[((sy1 * w + sx1) * 4 + c) as usize] as u32;
                dst[((y * nw + x) * 4 + c) as usize] = ((s + 2) / 4) as u8;
            }
        }
    }
    (dst, nw, nh)
}

fn downsample_r8_3d(src: &[u8], side: u32) -> (Vec<u8>, u32) {
    let ns = (side / 2).max(1);
    let mut dst = vec![0u8; (ns * ns * ns) as usize];
    let s = side as usize;
    let n = ns as usize;
    for z in 0..n {
        for y in 0..n {
            for x in 0..n {
                let mut sum = 0u32;
                for dz in 0..2 {
                    for dy in 0..2 {
                        for dx in 0..2 {
                            let sx = (x * 2 + dx).min(s - 1);
                            let sy = (y * 2 + dy).min(s - 1);
                            let sz = (z * 2 + dz).min(s - 1);
                            sum += src[sx + sy * s + sz * s * s] as u32;
                        }
                    }
                }
                dst[x + y * n + z * n * n] = ((sum + 4) / 8) as u8;
            }
        }
    }
    (dst, ns)
}

const UNIFORM_SLOTS: usize = 8; // 0: body, 1..=5: shells, 6: strands

struct CachedFluffyTarget {
    pixels: u32,
    bytes_per_row: u32,
    _msaa_tex: wgpu::Texture,
    msaa_view: wgpu::TextureView,
    resolve_tex: wgpu::Texture,
    resolve_view: wgpu::TextureView,
    _depth_tex: wgpu::Texture,
    depth_view: wgpu::TextureView,
    readback_buf: wgpu::Buffer,
}

pub struct FluffyRenderer {
    mesh_pipeline: wgpu::RenderPipeline,
    strand_pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    uniform_buf: wgpu::Buffer,
    uniform_stride: u32,
    uniform_bytes: Vec<u8>,
    eye_tex: wgpu::Texture,
    dye_tex: wgpu::Texture,
    paint: PaintTexture,
    geometries: HashMap<String, GpuGeometry>,
    socket_tiles: HashMap<String, Vec<u8>>,
    uploaded_contours: [String; 2],
    uploaded_dye: String,
    target: Option<CachedFluffyTarget>,
}

impl FluffyRenderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fluffy.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("fluffy.wgsl").into()),
        });

        let min_align = device.limits().min_uniform_buffer_offset_alignment.max(256);
        let uniform_stride = align_to(std::mem::size_of::<FluffyUniforms>() as u32, min_align);
        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("fluffy_uniforms"),
            size: (uniform_stride as usize * UNIFORM_SLOTS) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let repeat_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("fluffy_repeat"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let clamp_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("fluffy_clamp"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        // 128x128 fiber tile with full mip chain
        let pile_mips = 8u32; // 128 -> 1
        let pile_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("fluffy_pile"),
            size: wgpu::Extent3d {
                width: 128,
                height: 128,
                depth_or_array_layers: 1,
            },
            mip_level_count: pile_mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut mip_data = fiber_tile_rgba();
        let (mut mw, mut mh) = (128u32, 128u32);
        for level in 0..pile_mips {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &pile_tex,
                    mip_level: level,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &mip_data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * mw),
                    rows_per_image: Some(mh),
                },
                wgpu::Extent3d {
                    width: mw,
                    height: mh,
                    depth_or_array_layers: 1,
                },
            );
            if level + 1 < pile_mips {
                let (next, nw, nh) = downsample_rgba_2d(&mip_data, mw, mh);
                mip_data = next;
                mw = nw;
                mh = nh;
            }
        }

        // 64x64x64 3D brushedPile root volume with full mip chain
        let vol_mips = 7u32; // 64 -> 1
        let brushed_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("fluffy_brushed_pile"),
            size: wgpu::Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 64,
            },
            mip_level_count: vol_mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut vol_data = root_volume(64);
        let mut side = 64u32;
        for level in 0..vol_mips {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &brushed_tex,
                    mip_level: level,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &vol_data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(side),
                    rows_per_image: Some(side),
                },
                wgpu::Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: side,
                },
            );
            if level + 1 < vol_mips {
                let (next, ns) = downsample_r8_3d(&vol_data, side);
                vol_data = next;
                side = ns;
            }
        }

        // Eye socket 2x96 x 96 R8Unorm
        let eye_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("fluffy_eye_field"),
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

        // Dye ramp 96x1 Rgba8Unorm
        let dye_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("fluffy_dye_ramp"),
            size: wgpu::Extent3d {
                width: DYE_RAMP_SIZE as u32,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        let paint = PaintTexture::new(device);

        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fluffy_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: std::num::NonZeroU64::new(
                            std::mem::size_of::<FluffyUniforms>() as u64,
                        ),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                PaintTexture::layout_entry(7),
            ],
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fluffy_bg"),
            layout: &bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &uniform_buf,
                        offset: 0,
                        size: std::num::NonZeroU64::new(
                            std::mem::size_of::<FluffyUniforms>() as u64,
                        ),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(
                        &pile_tex.create_view(&wgpu::TextureViewDescriptor::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&repeat_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(
                        &eye_tex.create_view(&wgpu::TextureViewDescriptor::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&clamp_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(
                        &brushed_tex.create_view(&wgpu::TextureViewDescriptor::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(
                        &dye_tex.create_view(&wgpu::TextureViewDescriptor::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(&paint.view),
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fluffy_layout"),
            bind_group_layouts: &[&bgl],
            push_constant_ranges: &[],
        });

        let depth_stencil = Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth24Plus,
            depth_write_enabled: true,
            depth_compare: wgpu::CompareFunction::LessEqual,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        });

        let color_targets = [Some(wgpu::ColorTargetState {
            format: wgpu::TextureFormat::Rgba8Unorm,
            blend: None,
            write_mask: wgpu::ColorWrites::ALL,
        })];

        let mesh_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("fluffy_mesh_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_mesh"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: 24,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x3,
                            offset: 0,
                            shader_location: 0,
                        },
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x3,
                            offset: 12,
                            shader_location: 1,
                        },
                    ],
                }],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Cw,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: depth_stencil.clone(),
            multisample: wgpu::MultisampleState {
                count: 4,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &color_targets,
            }),
            multiview: None,
            cache: None,
        });

        let strand_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("fluffy_strand_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_strand"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: 32,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &[
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x3,
                            offset: 0,
                            shader_location: 0,
                        },
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x3,
                            offset: 12,
                            shader_location: 1,
                        },
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x2,
                            offset: 24,
                            shader_location: 2,
                        },
                    ],
                }],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                front_face: wgpu::FrontFace::Cw,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil,
            multisample: wgpu::MultisampleState {
                count: 4,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &color_targets,
            }),
            multiview: None,
            cache: None,
        });

        Self {
            mesh_pipeline,
            strand_pipeline,
            bind_group,
            uniform_buf,
            uniform_stride,
            uniform_bytes: vec![0u8; uniform_stride as usize * UNIFORM_SLOTS],
            eye_tex,
            dye_tex,
            paint,
            geometries: HashMap::new(),
            socket_tiles: HashMap::new(),
            uploaded_contours: [String::new(), String::new()],
            uploaded_dye: String::new(),
            target: None,
        }
    }

    fn ensure_target(&mut self, device: &wgpu::Device, pixels: u32) {
        if self.target.as_ref().is_some_and(|t| t.pixels == pixels) {
            return;
        }
        let msaa_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("fluffy_msaa"),
            size: wgpu::Extent3d { width: pixels, height: pixels, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 4,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let resolve_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("fluffy_resolve"),
            size: wgpu::Extent3d { width: pixels, height: pixels, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let depth_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("fluffy_depth"),
            size: wgpu::Extent3d { width: pixels, height: pixels, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 4,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth24Plus,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let msaa_view = msaa_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let resolve_view = resolve_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let depth_view = depth_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let bytes_per_row = align_to(pixels * 4, wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let readback_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("fluffy_readback"),
            size: (bytes_per_row * pixels) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        self.target = Some(CachedFluffyTarget {
            pixels,
            bytes_per_row,
            _msaa_tex: msaa_tex,
            msaa_view,
            resolve_tex,
            resolve_view,
            _depth_tex: depth_tex,
            depth_view,
            readback_buf,
        });
    }

    fn ensure_geometry(
        &mut self,
        device: &wgpu::Device,
        shape_key: &str,
        shape: &MaterialShape<'_>,
        cell: f64,
    ) {
        let cell_key = (cell * 100.0).round() as u32;
        let want_sockets = cell == STEP
            || MESH_CELLS
                .iter()
                .any(|&(up_to, width)| width == cell && fluffy_detail(up_to).fine_sockets);

        if let Some(geom) = self.geometries.get_mut(shape_key) {
            if !geom.surfaces.contains_key(&cell_key) {
                let mesh = build_mesh(
                    shape,
                    MeshOptions {
                        cell,
                        sockets: want_sockets,
                        roots: false,
                    },
                );
                let surf = upload_surface(device, &mesh);
                geom.surfaces.insert(cell_key, surf);
            }
            return;
        }

        if self.geometries.len() >= 16 {
            self.geometries.clear();
        }
        let mesh = build_mesh(
            shape,
            MeshOptions {
                cell,
                sockets: want_sockets,
                roots: true,
            },
        );
        let surf = upload_surface(device, &mesh);
        let roots_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("fluffy_roots"),
            contents: bytemuck::cast_slice(&mesh.roots),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let b = shape.bounds();
        let rx = (b.max_x - b.min_x) / 2.0;
        let ry = (b.max_y - b.min_y) / 2.0;
        let rz = shape.half_depth();
        let mut surfaces = HashMap::new();
        surfaces.insert(cell_key, surf);
        self.geometries.insert(
            shape_key.to_string(),
            GpuGeometry {
                surfaces,
                roots_buf,
                strand_count: mesh.roots.len() / 8,
                cx: b.min_x + rx,
                cy: b.min_y + ry,
                extent: [rx as f32, ry as f32, rz as f32],
                radius: ((rx * rx + ry * ry + rz * rz).sqrt() + PILE_REACH).ceil(),
            },
        );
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
        paint: Option<&SurfacePaint>,
        scale: f64,
        finish: FluffyFinish,
    ) -> RenderedMaterial {
        let (pixels, cx, cy, radius) = self.encode_render(
            device, queue, shape_key, shape, view, color_hex, ink_hex, eyes, paint, scale, finish,
        );
        let tgt = self.target.as_ref().unwrap();
        let rgba = read_buffer_rgba(device, &tgt.readback_buf, pixels, tgt.bytes_per_row);
        RenderedMaterial { rgba, size: pixels, cx, cy, radius }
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
        paint: Option<&SurfacePaint>,
        scale: f64,
        finish: FluffyFinish,
    ) -> RenderedMaterial {
        let (pixels, cx, cy, radius) = self.encode_render(
            device, queue, shape_key, shape, view, color_hex, ink_hex, eyes, paint, scale, finish,
        );
        let tgt = self.target.as_ref().unwrap();
        let rgba = read_buffer_rgba_async(device, &tgt.readback_buf, pixels, tgt.bytes_per_row).await;
        RenderedMaterial { rgba, size: pixels, cx, cy, radius }
    }

    #[allow(clippy::too_many_arguments)]
    fn encode_render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        shape_key: &str,
        shape: &MaterialShape<'_>,
        view: ViewBasis,
        color_hex: &str,
        ink_hex: &str,
        eyes: &[SurfaceEye],
        paint: Option<&SurfacePaint>,
        scale: f64,
        finish: FluffyFinish,
    ) -> (u32, f64, f64, f64) {
        let detail = fluffy_detail(scale);
        self.ensure_geometry(device, shape_key, shape, detail.cell);
        let cell_key = (detail.cell * 100.0).round() as u32;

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
        if self.uploaded_dye != color_hex {
            let ramp = dye_ramp(rgb);
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.dye_tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &ramp,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some((DYE_RAMP_SIZE * 4) as u32),
                    rows_per_image: Some(1),
                },
                wgpu::Extent3d { width: DYE_RAMP_SIZE as u32, height: 1, depth_or_array_layers: 1 },
            );
            self.uploaded_dye = color_hex.to_string();
        }

        if let Some(paint) = paint {
            self.paint.upload(queue, paint);
        }
        let (mouth, mouth_open) = paint.and_then(|p| p.mouth).map_or(([0.0; 4], [0.0; 4]), |m| {
            (
                [m.x as f32, m.y as f32, m.half as f32, m.sag as f32],
                [m.open as f32, m.r as f32, 0.0, 0.0],
            )
        });
        let (pixels, cx, cy, radius, base_uniforms) = {
            let geom = &self.geometries[shape_key];
            let pixels = ((2.0 * geom.radius * scale).ceil() as u32).clamp(MIN_PIXELS, MAX_PIXELS);
            let base = FluffyUniforms {
                view_col0: [view.c_y as f32, (view.s_y * view.s_p) as f32, (-view.s_y * view.c_p) as f32, 0.0],
                view_col1: [0.0, view.c_p as f32, view.s_p as f32, 0.0],
                view_col2: [view.s_y as f32, (-view.c_y * view.s_p) as f32, view.facing as f32, 0.0],
                pivot_radius: [geom.cx as f32, geom.cy as f32, 0.0, geom.radius as f32],
                extent_shell: [geom.extent[0], geom.extent[1], geom.extent[2], 0.0],
                color_strand: [
                    (rgb[0] / 255.0) as f32,
                    (rgb[1] / 255.0) as f32,
                    (rgb[2] / 255.0) as f32,
                    (ROOT_PASSES as f32) / (detail.strand_passes as f32),
                ],
                ink_flags: [(ink_rgb[0] / 255.0) as f32, (ink_rgb[1] / 255.0) as f32, (ink_rgb[2] / 255.0) as f32, paint.map_or(-1.0, |_| paint_lod(2.0 * geom.radius / pixels as f64))],
                eye_region0: eye_regions[0],
                eye_region1: eye_regions[1],
                eye_size,
                mouth,
                mouth_open,
                pass_info: [0, if detail.fewer_reads { 1 } else { 0 }, finish.uniform(), 0],
            };
            (pixels, geom.cx, geom.cy, geom.radius, base)
        };

        // Write all uniform slots (body + shells + strands) in one staging upload
        let stride = self.uniform_stride as usize;
        let sz = std::mem::size_of::<FluffyUniforms>();
        self.uniform_bytes[0..sz].copy_from_slice(bytemuck::bytes_of(&base_uniforms));
        let pile = finish == FluffyFinish::Fluffy;
        for layer in 1..=detail.drawn_shells {
            let mut u_shell = base_uniforms;
            u_shell.extent_shell[3] = layer as f32 / detail.shells as f32;
            u_shell.pass_info[0] = 1;
            let off = layer * stride;
            self.uniform_bytes[off..(off + sz)].copy_from_slice(bytemuck::bytes_of(&u_shell));
        }
        let strand_slot = detail.drawn_shells + 1;
        {
            let mut u_strand = base_uniforms;
            u_strand.pass_info[0] = 2;
            let off = strand_slot * stride;
            self.uniform_bytes[off..(off + sz)].copy_from_slice(bytemuck::bytes_of(&u_strand));
        }
        queue.write_buffer(&self.uniform_buf, 0, &self.uniform_bytes);

        self.ensure_target(device, pixels);
        let tgt = self.target.as_ref().unwrap();
        let geom = &self.geometries[shape_key];
        let surf = &geom.surfaces[&cell_key];
        let body_range = if detail.fine_sockets { surf.fine } else { surf.coarse };
        let strand_instances = roots_in(geom.strand_count, detail.strand_passes) as u32;

        // ONE single RenderPass + ONE single queue.submit() for body + all shells + strands!
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("fluffy_single_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &tgt.msaa_view,
                    resolve_target: Some(&tgt.resolve_view),
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &tgt.depth_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            // Body
            rp.set_pipeline(&self.mesh_pipeline);
            rp.set_bind_group(0, &self.bind_group, &[0]);
            rp.set_vertex_buffer(0, surf.vertex_buf.slice(..));
            rp.set_index_buffer(surf.index_buf.slice(..), wgpu::IndexFormat::Uint32);
            rp.draw_indexed(body_range.start..(body_range.start + body_range.count), 0, 0..1);
            // Matte is the bare body: no shells, no strands.
            let (shell_layers, strand_instances) = if pile {
                (detail.drawn_shells, strand_instances)
            } else {
                (0, 0)
            };
            // Shells
            for layer in 1..=shell_layers {
                rp.set_bind_group(0, &self.bind_group, &[(layer as u32) * self.uniform_stride]);
                rp.draw_indexed(surf.coarse.start..(surf.coarse.start + surf.coarse.count), 0, 0..1);
            }
            // Strands
            if strand_instances > 0 {
                rp.set_pipeline(&self.strand_pipeline);
                rp.set_bind_group(0, &self.bind_group, &[(strand_slot as u32) * self.uniform_stride]);
                rp.set_vertex_buffer(0, geom.roots_buf.slice(..));
                rp.draw(0..8, 0..strand_instances);
            }
        }
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &tgt.resolve_tex,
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
            wgpu::Extent3d { width: pixels, height: pixels, depth_or_array_layers: 1 },
        );
        queue.submit(Some(enc.finish()));
        (pixels, cx, cy, radius)
    }
}

fn upload_surface(device: &wgpu::Device, mesh: &crate::fluffy::mesh::FluffyMesh) -> GpuSurface {
    let vertex_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("fluffy_verts"),
        contents: bytemuck::cast_slice(&mesh.vertices),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let index_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("fluffy_indices"),
        contents: bytemuck::cast_slice(&mesh.indices),
        usage: wgpu::BufferUsages::INDEX,
    });
    GpuSurface {
        vertex_buf,
        index_buf,
        coarse: mesh.coarse,
        fine: mesh.fine,
    }
}

pub(crate) fn align_to(val: u32, align: u32) -> u32 {
    val.div_ceil(align) * align
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn read_buffer_rgba(
    device: &wgpu::Device,
    buf: &wgpu::Buffer,
    pixels: u32,
    bytes_per_row: u32,
) -> Vec<u8> {
    let slice = buf.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |res| {
        let _ = tx.send(res);
    });
    device.poll(wgpu::Maintain::Wait);
    rx.recv().unwrap().unwrap();
    extract_mapped_rgba(buf, pixels, bytes_per_row)
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn read_buffer_rgba(
    _device: &wgpu::Device,
    _buf: &wgpu::Buffer,
    pixels: u32,
    _bytes_per_row: u32,
) -> Vec<u8> {
    // On wasm32, use `read_buffer_rgba_async` (synchronous GPU readback is disallowed on browser main thread).
    vec![0u8; (pixels * pixels * 4) as usize]
}

pub(crate) async fn read_buffer_rgba_async(
    device: &wgpu::Device,
    buf: &wgpu::Buffer,
    pixels: u32,
    bytes_per_row: u32,
) -> Vec<u8> {
    let slice = buf.slice(..);
    let ready = std::sync::Arc::new(std::sync::Mutex::new((
        None::<Result<(), wgpu::BufferAsyncError>>,
        None::<std::task::Waker>,
    )));
    let ready_cb = ready.clone();
    slice.map_async(wgpu::MapMode::Read, move |res| {
        let mut guard = ready_cb.lock().unwrap();
        guard.0 = Some(res);
        if let Some(w) = guard.1.take() {
            w.wake();
        }
    });
    device.poll(wgpu::Maintain::Poll);
    std::future::poll_fn(|cx| {
        device.poll(wgpu::Maintain::Poll);
        let mut guard = ready.lock().unwrap();
        if let Some(res) = guard.0.take() {
            std::task::Poll::Ready(res)
        } else {
            guard.1 = Some(cx.waker().clone());
            std::task::Poll::Pending
        }
    })
    .await
    .unwrap();
    extract_mapped_rgba(buf, pixels, bytes_per_row)
}

fn extract_mapped_rgba(buf: &wgpu::Buffer, pixels: u32, bytes_per_row: u32) -> Vec<u8> {
    let data = buf.slice(..).get_mapped_range();
    let mut out = vec![0u8; (pixels * pixels * 4) as usize];
    for y in 0..pixels as usize {
        let src_start = y * bytes_per_row as usize;
        let dst_start = y * pixels as usize * 4;
        out[dst_start..(dst_start + pixels as usize * 4)]
            .copy_from_slice(&data[src_start..(src_start + pixels as usize * 4)]);
    }
    drop(data);
    buf.unmap();
    out
}
