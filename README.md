# bot-mascot

> Clean-room Rust and WebAssembly port of [Open Bot Avatar (oba)](https://github.com/DominikScholz/open-bot-avatar) by Dominik Scholz.

`bot-mascot` is a Rust avatar engine for native apps (Metal, Vulkan, DirectX 12) and the web (WebAssembly + Canvas2D / WebGL2). It turns a single two-dimensional Scalable Vector Graphics (SVG) silhouette into an animated, stateful bot mascot with flat vector, fluffy fur, and ray-marched glass materials.

Try the interactive studio online at [orbiq-one.github.io/bot-mascot](https://orbiq-one.github.io/bot-mascot/).

## Repository layout

| Path | Description |
| --- | --- |
| [`crates/bot-mascot-core`](crates/bot-mascot-core) | Pure-Rust geometry, signed distance field, 3D volume inference, animation, mood, gaze, and SVG engine. Zero graphics processing unit (GPU) or Document Object Model (DOM) dependencies. |
| [`crates/bot-mascot-render`](crates/bot-mascot-render) | Cross-platform renderer with `Material::Flat` (`tiny-skia`), `Material::Fluffy` (surface-nets 3D mesh + `wgpu` fur shader), and `Material::Glass` (3D SDF + `wgpu` refraction shader). |
| [`crates/bot-mascot-wasm`](crates/bot-mascot-wasm) | Thin WebAssembly (WASM) bindings (`~202 KiB` gzipped total with JS) using browser Canvas2D for `flat` and a shared WebGL2 driver for `fluffy` and `glass`, plus a TypeScript [`mountAvatar`](crates/bot-mascot-wasm/web/mount.ts) wrapper. Prebuilt artifacts live in `crates/bot-mascot-wasm/pkg`. |
| [`apps/studio`](apps/studio) | Interactive React and Vite studio for previewing shapes, states, moods, colors, and materials in the browser. |
| [`gallery`](gallery) | Community avatar JSON definitions and color presets. |

## Use from SwiftUI (macOS and iOS)

See the [SwiftUI guide](docs/swift.md) for the `BotAvatar` view, XCFramework builds, and Xcode setup.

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

## Use from a Go app on macOS

The [Go module](go) loads the native Rust renderer with `purego`. The [AppKit example](go/examples/desktop) uses `github.com/tmc/apple` without cgo or a web view.

To run the example on Apple Silicon, install Rust and Go 1.26 or later. From the repository root, run:

```sh
cargo build --release -p bot-mascot-ffi
export BOT_MASCOT_DYLIB="$PWD/target/release/libbot_mascot_ffi.dylib"
cd go
CGO_ENABLED=0 go test ./...
CGO_ENABLED=0 go run ./examples/desktop
```

Import `mascot "github.com/orbiq-one/bot-mascot/go"` to render frames without AppKit:

```go
avatar, err := mascot.New(mascot.Options{Shape: "mug", Material: mascot.Fluffy, Size: 512})
if err != nil {
    return err
}
defer avatar.Close()
avatar.SetState(mascot.Working)
avatar.SetMood(mascot.Happy)
frame, err := avatar.Render(time.Now())
if err != nil {
    return err
}
return png.Encode(w, frame) // w is an io.Writer.
```

Keep the avatar open across frames to reuse the renderer. GPU materials read pixels back to CPU memory before display.

To distribute a macOS app, copy the matching `libbot_mascot_ffi.dylib` into the app bundle's `Contents/Frameworks` directory. Sign the library before signing the app. Leave `BOT_MASCOT_DYLIB` unset to load the bundled library. End users don't need Rust.

## Use from a web app (Bun)

Prebuilt WASM and JavaScript artifacts are committed under `crates/bot-mascot-wasm/pkg`, so consumers do not need a Rust toolchain or an npm registry publish.

### Install from GitHub

Install the package directly from GitHub with Bun:

```sh
bun add github:orbiq-one/bot-mascot
```

If you use Vite, exclude `@orbiq-one/bot-mascot` from `optimizeDeps` in `vite.config.ts` so Vite preserves the WASM URL:

```ts
optimizeDeps: {
  exclude: ['@orbiq-one/bot-mascot'],
}
```

### Mount a live avatar in TypeScript

Import the WASM module alongside the [`mountAvatar`](crates/bot-mascot-wasm/web/mount.ts) helper:

```ts
import initWasm, * as wasm from '@orbiq-one/bot-mascot';
import { mountAvatar } from '@orbiq-one/bot-mascot/mount';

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

### Rebuild the WASM package from Rust

If you modify Rust code, rebuild `crates/bot-mascot-wasm/pkg` with Bun:

1. Install the `wasm32-unknown-unknown` target and `wasm-bindgen-cli`:

   ```sh
   rustup target add wasm32-unknown-unknown
   cargo install wasm-bindgen-cli
   ```

2. Rebuild the thin Canvas2D WASM package (`~177 KiB` gzipped):

   ```sh
   bun run build:wasm
   ```

To include the self-contained WebGPU and WebGL2 backend for `fluffy` and `glass` inside WASM, run `bun run build:wasm:wgpu` instead.

## Run the web studio

Install workspace dependencies with Bun and start the Vite dev server from the repository root:

```sh
bun install
bun run dev:studio
```

## Run tests and checks

Run the Rust test suite, WASM compilation check, and studio build from the repository root:

```sh
# Unit and integration tests (core, mesh/dye/SDF, headless CPU + GPU render)
cargo test --workspace

# Verify WASM compilation
cargo check --target wasm32-unknown-unknown -p bot-mascot-wasm

# Typecheck and build the web studio
bun run typecheck && bun run build:studio
```

## Credits

`bot-mascot` is a clean-room Rust and WebAssembly implementation of [Open Bot Avatar (oba)](https://github.com/DominikScholz/open-bot-avatar) by Dominik Scholz. The avatar JSON specification, built-in starter shapes, gallery avatars, material shading model, and studio design originate from Open Bot Avatar.

## License

MIT
