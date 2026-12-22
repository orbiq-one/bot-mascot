# Using `bot-mascot` in Rust

Add the crates you need from Git in your `Cargo.toml`:

```toml
[dependencies]
# Core SVG, animation, and 3D volume engine (zero GPU dependencies)
bot-mascot-core = { git = "https://github.com/orbiq-one/bot-mascot.git" }

# Optional: native CPU + GPU rasterizer (flat, fluffy, glass, matte, metal, soft)
bot-mascot-render = { git = "https://github.com/orbiq-one/bot-mascot.git" }
```

To use only the pure-CPU 3D mesh, dye ramp, SDF, and soft-body bakers without `wgpu` or `tiny-skia`, disable default features on `bot-mascot-render`:

```toml
[dependencies]
bot-mascot-render = { git = "https://github.com/orbiq-one/bot-mascot.git", default-features = false }
```

## Render SVG or RGBA pixels

The following example renders a built-in mascot as both an SVG string and a 256×256 premultiplied RGBA buffer:

```rust
use bot_mascot_core::{
    get_example, render_avatar_svg, AvatarMood, AvatarState, RenderOptions, StateInput,
};
use bot_mascot_render::{AvatarRenderer, Material};

let mug = get_example("mug").unwrap();
let opts = RenderOptions {
    color: Some("#ff6a1a".into()),
    state: Some(StateInput::BuiltIn(AvatarState::Working)),
    mood: Some(AvatarMood::Happy),
    time: Some(2.3),
    state_age: Some(2.1),
    ..Default::default()
};

// Pure-CPU standalone SVG
let svg = render_avatar_svg(&mug, &opts).unwrap();

// Rasterized RGBA pixels (Flat, Fluffy, Glass, Matte, Metal, or Soft)
let mut renderer = AvatarRenderer::new();
let img = renderer.render(&mug, &opts, Material::Fluffy, 256).unwrap();
let straight_rgba = img.to_straight_rgba();
```

## Get the silhouette

`Silhouette::new(&definition)` merges the body's subpaths into one outline of `M`, `L`, `Q`, `C` and `Z` segments and gives the two resting eyes, for drawing the avatar yourself. It is part of `bot-mascot-core` and renders nothing:

```rust
let mug = bot_mascot_core::Silhouette::new(&get_example("mug").unwrap())?;
let svg_path = mug.outline_path();
let [left, right] = mug.eyes;
```

## Real-time rendering and `wgpu` integration

- For animation loops, create a `PreparedAvatar` once per avatar definition and reuse it across frames instead of re-preparing geometry on every tick.
- To integrate with an existing `wgpu` application, construct the renderer with `AvatarRenderer::from_wgpu(device, queue)`.
- Enumerate all built-in materials with `Material::ALL` or `Material::names()`.
