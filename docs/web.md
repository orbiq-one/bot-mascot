# Using `bot-mascot` on the Web (TypeScript / Bun)

Prebuilt WebAssembly and JavaScript artifacts are committed under [`crates/bot-mascot-wasm/pkg`](../crates/bot-mascot-wasm/pkg), so consumers do not need a Rust toolchain or an npm registry publish.

## Install from GitHub

Install the package directly from GitHub with Bun:

```sh
bun add github:orbiq-one/bot-mascot
```

If you use Vite, exclude `@orbiq-one/bot-mascot` from `optimizeDeps` in `vite.config.ts` so Vite preserves the `.wasm` URL:

```ts
optimizeDeps: {
  exclude: ['@orbiq-one/bot-mascot'],
}
```

## Mount a live avatar in TypeScript

Import the WASM module alongside the [`mountAvatar`](../crates/bot-mascot-wasm/web/mount.ts) helper:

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

`definition` takes any [avatar definition](avatar-format.md), version 1 or 2. `material` is `'flat'` or one of the exported tokens `fluffy`, `glass`, `matte`, `metal` and `soft`. `detail: 'simple'` draws the body and eyes alone.

## Draw the silhouette yourself

`avatarSilhouette` returns a merged outline and the two resting eyes of a built-in avatar's id or a definition, in the `0 0 100 100` viewBox. It throws on invalid input and needs no DOM:

```ts
import { avatarSilhouette } from '@orbiq-one/bot-mascot/mount';

const { outline, eyes } = avatarSilhouette(wasm, 'mug');
ctx.stroke(new Path2D(outline));
```

See [Development](development.md#rebuild-the-wasm-package) if you need to rebuild the WASM package from Rust source.
