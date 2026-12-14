# bot-mascot

`bot-mascot` is a Rust avatar engine for native apps (Metal, Vulkan, DirectX 12) and the web (WebAssembly + Canvas2D / WebGPU). It turns a single two-dimensional Scalable Vector Graphics (SVG) silhouette into an animated, stateful bot mascot with flat vector, fluffy fur, and ray-marched glass materials.

## Repository layout

| Path | Description |
| --- | --- |
| [`crates/bot-mascot-core`](crates/bot-mascot-core) | Pure-Rust geometry, signed distance field, 3D volume inference, animation, mood, gaze, and SVG engine. Zero graphics processing unit (GPU) or Document Object Model (DOM) dependencies. |
| [`crates/bot-mascot-render`](crates/bot-mascot-render) | Cross-platform renderer with `Material::Flat` (`tiny-skia`), `Material::Fluffy` (surface-nets 3D mesh + `wgpu` fur shader), and `Material::Glass` (3D SDF + `wgpu` refraction shader). |
| [`crates/bot-mascot-wasm`](crates/bot-mascot-wasm) | Thin WebAssembly (WASM) bindings (`~177 KiB` gzipped) using browser Canvas2D by default, with an optional `wgpu-backend` feature and a TypeScript [`mountAvatar`](crates/bot-mascot-wasm/web/mount.ts) wrapper. |
| [`apps/studio`](apps/studio) | Interactive React and Vite studio for previewing shapes, states, moods, colors, and materials in the browser. |
| [`gallery`](gallery) | Community avatar JSON definitions and color presets. |

## Use from another Rust project

Add the crates you need from Git in your `Cargo.toml`:

```toml
[dependencies]
# Core SVG, animation, and 3D volume engine (zero GPU dependencies)
bot-mascot-core = { git = "https://github.com/orbiq-one/bot-mascot.git" }

# Optional: native CPU + GPU rasterizer (flat, fluffy, glass)
bot-mascot-render = { git = "https://github.com/orbiq-one/bot-mascot.git" }
```

To use only the pure-CPU 3D mesh, dye ramp, and SDF bakers without `wgpu` or `tiny-skia`, disable default features on `bot-mascot-render`:

```toml
[dependencies]
bot-mascot-render = { git = "https://github.com/orbiq-one/bot-mascot.git", default-features = false }
```

### Render SVG or RGBA pixels in Rust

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

// Rasterized RGBA pixels (Flat, Fluffy, or Glass)
let mut renderer = AvatarRenderer::new();
let img = renderer.render(&mug, &opts, Material::Fluffy, 256).unwrap();
let straight_rgba = img.to_straight_rgba();
```

For real-time loops, create a `PreparedAvatar` once per avatar definition and reuse it across frames instead of re-preparing geometry on every tick. To integrate with an existing `wgpu` application, construct the renderer with `AvatarRenderer::from_wgpu(device, queue)`.

## Use from a web app

The WASM crate builds to `~177 KiB` gzipped (`~148 KiB` Brotli) by painting directly to browser Canvas2D via cached `Path2D` instances while keeping geometry, animation, and 3D math in Rust.

### Build the WASM package

1. Install the `wasm32-unknown-unknown` target and `wasm-bindgen-cli`:

   ```sh
   rustup target add wasm32-unknown-unknown
   cargo install wasm-bindgen-cli
   ```

2. Build the package into `crates/bot-mascot-wasm/pkg`:

   ```sh
   cd crates/bot-mascot-wasm
   pnpm run build
   ```

To include the self-contained WebGPU and WebGL2 backend for `fluffy` and `glass` inside WASM, run `pnpm run build:wgpu` instead.

### Mount a live avatar in TypeScript

Import the generated WASM module alongside the [`mountAvatar`](crates/bot-mascot-wasm/web/mount.ts) helper:

```ts
import initWasm, * as wasm from '@orbiq-one/bot-mascot-wasm';
import { mountAvatar } from '@orbiq-one/bot-mascot-wasm/mount';

await initWasm();

const examples = JSON.parse(wasm.examplesJson());
const host = document.getElementById('avatar')!;

const avatar = mountAvatar(wasm, host, {
  definition: examples[0],
  color: '#ff6a1a',
  state: 'working',
  mood: 'happy',
  followPointer: true,
});

// Update props without remounting
avatar.update({ state: 'done', mood: 'happy' });

// Clean up listeners and WASM memory when done
avatar.destroy();
```

## Run the web studio

Start the local React and Vite studio to explore shapes, states, and animations:

```sh
cd apps/studio
pnpm install
pnpm run build:wasm
pnpm dev
```

## Run tests and checks

Run the Rust test suite, WASM compilation check, and studio build from the repository root:

```sh
# Unit and integration tests (core, mesh/dye/SDF, headless CPU + GPU render)
cargo test --workspace

# Verify WASM compilation
cargo check --target wasm32-unknown-unknown -p bot-mascot-wasm

# Typecheck and build the web studio
cd apps/studio && pnpm typecheck && pnpm build
```

## License

MIT
