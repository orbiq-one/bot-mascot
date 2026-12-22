# bot-mascot

> Clean-room Rust and WebAssembly port of [Open Bot Avatar (oba)](https://github.com/DominikScholz/open-bot-avatar) by Dominik Scholz.

`bot-mascot` turns a single 2D SVG silhouette into an animated, stateful bot mascot with flat vector, fluffy fur, glass, matte, metal, and soft materials. It runs natively (Metal, Vulkan, DirectX 12) and in the browser (WebAssembly + Canvas2D / WebGL2).

Try the interactive studio at [orbiq-one.github.io/bot-mascot](https://orbiq-one.github.io/bot-mascot/).

To have a coding agent design avatars for you, give it this link: [orbiq-one.github.io/bot-mascot/skill.txt](https://orbiq-one.github.io/bot-mascot/skill.txt).

## Documentation

- [Web (TypeScript / WASM)](docs/web.md) — Install with Bun, Vite setup, and `mountAvatar` usage
- [Avatar format](docs/avatar-format.md) — The avatar JSON, including colored features and mouths (version 2)
- [Rust](docs/rust.md) — `bot-mascot-core` and `bot-mascot-render` crates, SVG/RGBA rendering, and `wgpu` integration
- [SwiftUI (macOS & iOS)](docs/swift.md) — `BotAvatar` view, XCFramework builds, and Xcode setup
- [Go (macOS)](docs/go.md) — Pure-Go bindings via `purego`, AppKit demo, and app bundling
- [Development](docs/development.md) — Running the studio, rebuilding WASM, and running tests

## Quick start (web studio)

```sh
bun install
bun run dev:studio
```

## Repository layout

| Path | Description |
| --- | --- |
| [`crates/bot-mascot-core`](crates/bot-mascot-core) | Pure-Rust geometry, SDF, 3D volume inference, animation, mood, gaze, and SVG engine (no GPU or DOM dependencies). |
| [`crates/bot-mascot-render`](crates/bot-mascot-render) | Cross-platform CPU + `wgpu` renderer (`flat`, `fluffy`, `glass`, `matte`, `metal`, `soft`). |
| [`crates/bot-mascot-ffi`](crates/bot-mascot-ffi) | C ABI bindings used by the Swift and Go packages. |
| [`crates/bot-mascot-wasm`](crates/bot-mascot-wasm) | Thin WASM bindings, TypeScript [`mountAvatar`](crates/bot-mascot-wasm/web/mount.ts) wrapper, and prebuilt artifacts in `pkg/`. |
| [`swift`](swift) | Native SwiftUI view, SwiftPM demo, and Apple XCFramework build script. |
| [`go`](go) | Pure-Go macOS bindings (`purego`) and AppKit desktop example. |
| [`apps/studio`](apps/studio) | Interactive React + Vite studio for previewing shapes, states, moods, colors, and materials. |
| [`gallery`](gallery) | Community avatar JSON definitions and color presets. |

## Credits

Clean-room Rust and WebAssembly implementation of [Open Bot Avatar (oba)](https://github.com/DominikScholz/open-bot-avatar) by Dominik Scholz. The avatar JSON specification, built-in starter shapes, gallery avatars, material shading model, and studio design originate from Open Bot Avatar.

## License

[MIT](LICENSE)
