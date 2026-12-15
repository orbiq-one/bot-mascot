#[cfg(feature = "gpu")]
pub mod renderer;
pub mod sdf;

#[cfg(feature = "gpu")]
pub use renderer::GlassRenderer;
pub use sdf::{bake_volume_3d, bake_volume_3d_with, f32_to_f16, BakedVolume3D, SdfOptions, GRID_HI, GRID_LO};

/// Which ray-marched look a `GlassRenderer` draws. Both share the SDF bake, bind layout,
/// uniforms and eye-socket tiles; only the shader and the SDF tuning differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlassStyle {
    Glass,
    Metal,
}

impl GlassStyle {
    #[cfg(feature = "gpu")]
    pub(crate) fn shader(self) -> (&'static str, &'static str) {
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
