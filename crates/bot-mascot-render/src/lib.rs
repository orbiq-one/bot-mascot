//! Cross-platform renderer for Open Bot Avatar (`bot-mascot-render`):
//! - Pure-CPU 3D geometry/SDF/dye builders (`fluffy::mesh`, `fluffy::dye`, `glass::sdf`) — zero GPU deps
//! - Optional `skia` (`tiny-skia` flat 2D rasterizer) and `gpu` (`wgpu` Metal/Vulkan/DX12/WebGPU/WebGL2)

#[cfg(feature = "skia")]
pub mod flat;
pub mod fluffy;
pub mod glass;
pub mod shape;
#[cfg(feature = "skia")]
pub mod socket;
#[cfg(feature = "gpu")]
mod renderer;

#[cfg(feature = "gpu")]
pub use renderer::AvatarRenderer;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Material {
    #[default]
    Flat,
    Fluffy,
    Glass,
}

impl Material {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "flat" => Some(Material::Flat),
            "fluffy" => Some(Material::Fluffy),
            "glass" => Some(Material::Glass),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Material::Flat => "flat",
            Material::Fluffy => "fluffy",
            Material::Glass => "glass",
        }
    }
}

/// Output image (premultiplied RGBA8, top-to-bottom).
pub struct RenderedAvatar {
    pub width: u32,
    pub height: u32,
    /// Premultiplied RGBA8 pixels (`width * height * 4` bytes).
    pub data: Vec<u8>,
}

impl RenderedAvatar {
    /// Convert premultiplied RGBA8 to unpremultiplied (straight) RGBA8 (e.g. for PNG export or Canvas ImageData).
    pub fn to_straight_rgba(&self) -> Vec<u8> {
        let mut out = self.data.clone();
        for px in out.chunks_exact_mut(4) {
            let a = px[3];
            if a > 0 && a < 255 {
                let af = a as f32 / 255.0;
                px[0] = ((px[0] as f32 / af).min(255.0) + 0.5) as u8;
                px[1] = ((px[1] as f32 / af).min(255.0) + 0.5) as u8;
                px[2] = ((px[2] as f32 / af).min(255.0) + 0.5) as u8;
            }
        }
        out
    }
}
