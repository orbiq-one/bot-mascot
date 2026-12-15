pub mod dye;
pub mod mesh;
#[cfg(feature = "gpu")]
pub mod renderer;

pub use dye::{dye_ramp, DYE_RAMP_RANGE, DYE_RAMP_SIZE};
pub use mesh::{build_mesh, fluffy_detail, roots_in, FluffyDetail, FluffyMesh, IndexRange, MeshOptions, ROOT_PASSES, STEP};
#[cfg(feature = "gpu")]
pub use renderer::{FluffyFinish, FluffyRenderer, RenderedMaterial};
