//! Cross-platform renderer for Open Bot Avatar (`bot-mascot-render`):
//! - Pure-CPU 3D geometry/SDF/dye builders (`fluffy::mesh`, `fluffy::dye`, `glass::sdf`) — zero GPU deps
//! - Optional `skia` (`tiny-skia` flat 2D rasterizer) and `gpu` (`wgpu` Metal/Vulkan/DX12/WebGPU/WebGL2)

#[cfg(feature = "gpu")]
mod blit;
#[cfg(feature = "skia")]
pub mod flat;
pub mod fluffy;
pub mod glass;
#[cfg(feature = "gpu")]
pub mod paint;
pub mod shape;
pub mod soft;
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
    Matte,
    Metal,
    Soft,
}

impl Material {
    /// Every built-in material, in display order. Use this (or [`Material::names`]) instead of
    /// copying the list into validators and pickers.
    pub const ALL: [Material; 6] = [
        Material::Flat,
        Material::Fluffy,
        Material::Glass,
        Material::Matte,
        Material::Metal,
        Material::Soft,
    ];

    /// Serializable names of every built-in material, in the order of [`Material::ALL`].
    pub fn names() -> impl Iterator<Item = &'static str> {
        Self::ALL.into_iter().map(Material::as_str)
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "flat" => Some(Material::Flat),
            "fluffy" => Some(Material::Fluffy),
            "glass" => Some(Material::Glass),
            "matte" => Some(Material::Matte),
            "metal" => Some(Material::Metal),
            "soft" => Some(Material::Soft),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Material::Flat => "flat",
            Material::Fluffy => "fluffy",
            Material::Glass => "glass",
            Material::Matte => "matte",
            Material::Metal => "metal",
            Material::Soft => "soft",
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_round_trips_and_is_unique() {
        for m in Material::ALL {
            assert_eq!(Material::parse(m.as_str()), Some(m));
        }
        let mut names: Vec<_> = Material::names().collect();
        let n = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), n);
        assert_eq!(Material::ALL[0], Material::default());
    }

    #[test]
    fn parse_rejects_unknown_and_wrong_case() {
        assert_eq!(Material::parse("nope"), None);
        assert_eq!(Material::parse("Glass"), None);
        assert_eq!(Material::parse(""), None);
    }
}
