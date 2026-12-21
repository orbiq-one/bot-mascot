# Development

## Run the web studio

Install workspace dependencies with Bun and start the Vite dev server from the repository root:

```sh
bun install
bun run dev:studio
```

## Rebuild the WASM package

If you modify Rust code, rebuild [`crates/bot-mascot-wasm/pkg`](../crates/bot-mascot-wasm/pkg) with Bun:

1. Install the `wasm32-unknown-unknown` target and `wasm-bindgen-cli`:

   ```sh
   rustup target add wasm32-unknown-unknown
   cargo install wasm-bindgen-cli
   ```

2. Rebuild the thin Canvas2D + WebGL2 WASM package:

   ```sh
   bun run build:wasm
   ```

To include the self-contained `wgpu` WebGPU/WebGL2 backend inside WASM instead, run:

```sh
bun run build:wasm:wgpu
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
