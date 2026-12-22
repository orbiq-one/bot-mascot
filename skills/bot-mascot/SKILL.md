---
name: bot-mascot
description: Design and integrate bot-mascot avatars, animated bot mascots defined in JSON. Use when designing a custom avatar or mascot (shape, colors, markings, mouth), generating Bot Mascot Studio preview links, or adding bot-mascot to a web, Rust, Swift or Go app.
---

# bot-mascot

Pick the branch that matches the task.

## 1. Design a custom avatar JSON

1. Read [`references/design-prompt.md`](references/design-prompt.md) completely. It holds the format, the hard limits and the design rules, with examples.
2. Pick the version. **Version 1** is a silhouette and eyes in one color, for subjects known by their outline (a mug, a rocket). **Version 2** adds `palette`, `features` and `mouth`, for subjects known by their colors or face (a bear, a penguin).
3. Design it, then check it against every rule in the guide.
4. Validate it with the engine whenever you can run code, and fix what it reports. In a scratch directory with Bun:

   ```sh
   bun add github:orbiq-one/bot-mascot
   ```

   ```ts
   // check.ts — bun check.ts avatar.json
   import init, * as wasm from '@orbiq-one/bot-mascot';
   const file = import.meta.resolve('@orbiq-one/bot-mascot').replace(/\.js$/, '_bg.wasm');
   await init({ module_or_path: await Bun.file(new URL(file)).arrayBuffer() });
   const json = await Bun.file(process.argv[2]).text();
   const result = JSON.parse(wasm.validateAvatarJson(json));
   console.log(result.ok ? 'valid' : result.errors.join('\n'));
   if (result.ok) await Bun.write('preview.svg', wasm.renderAvatarSvg(json, '{"size":512}'));
   ```

   If you can view images, look at `preview.svg` rendered at 512 and at 28 px and improve what does not read.
5. Give the user the JSON and a studio link to it (next section), whatever reply format the guide names.

Done when the engine says `valid`, or, without a way to run it, when every rule in the guide holds and you say that it is unchecked.

## 2. Preview or share in Bot Mascot Studio

Studio URL: `https://orbiq-one.github.io/bot-mascot/`

Query parameters:
- `avatar=<id>` — built-in starter or gallery id (`mug`, `controller`, `barbell`, `sprout`, etc.).
- `def=<base64url>` — UTF-8 JSON encoded as unpadded base64url (raw URL-encoded JSON also works), version 1 or 2; validated on load and added to the user's saved avatars. From a file: `bun -e 'console.log(Buffer.from(JSON.stringify(await Bun.file("avatar.json").json())).toString("base64url"))'`.
- `material=<name>` — `flat`, `fluffy` (default), `glass`, `matte`, `metal`, `soft`.
- `color=<value>` — 3/6-digit hex (with or without `#`) or swatch name (`white`, `brown`, `red`, `orange`, `amber`, `green`, `teal`, `blue`, `purple`, `pink`, `gray`). Omit it to keep a version 2 avatar's own body color.
- `state=<name>` — `idle` (default), `thinking`, `working`, `waiting`, `blocked`, `done`.
- `mood=<name>` — `neutral` (default), `happy`.

Example:
`https://orbiq-one.github.io/bot-mascot/?avatar=mug&material=metal&color=blue&state=working&mood=happy`

## 3. Integrate in a web app (TypeScript / Bun)

Install directly from GitHub (prebuilt WASM is committed in `crates/bot-mascot-wasm/pkg`):

```sh
bun add github:orbiq-one/bot-mascot
```

Vite gotcha — exclude the package from `optimizeDeps` so Vite preserves the `.wasm` asset URL:

```ts
optimizeDeps: { exclude: ['@orbiq-one/bot-mascot'] }
```

Mount a live avatar:

```ts
import initWasm, * as wasm from '@orbiq-one/bot-mascot';
import { mountAvatar, fluffy, glass, matte, metal, soft } from '@orbiq-one/bot-mascot/mount';

await initWasm();
const examples = JSON.parse(wasm.examplesJson());
const avatar = mountAvatar(wasm, hostElement, {
  definition: examples[0], // or your own JSON, version 1 or 2
  material: metal, // 'flat' | fluffy | glass | matte | metal | soft
  color: '#1f7cf2', // omit it to keep a version 2 avatar's own color
  state: 'working',
  mood: 'happy',
  followPointer: true,
});

avatar.update({ state: 'done', mood: 'happy' });
avatar.destroy();
```

Key WASM exports: `examplesJson()`, `getExampleJson(id)`, `validateAvatarJson(json)`, `materialIdsJson()`, `renderAvatarSvg(defJson, optsJson)`.

## 4. Integrate in Rust

```toml
[dependencies]
bot-mascot-core = { git = "https://github.com/orbiq-one/bot-mascot.git" }
bot-mascot-render = { git = "https://github.com/orbiq-one/bot-mascot.git" }
```

- Use `default-features = false` on `bot-mascot-render` for pure-CPU mesh/dye/SDF/soft builders without `wgpu` or `tiny-skia`.
- Native `Material` variants: `Flat`, `Fluffy`, `Glass`, `Matte`, `Metal`, `Soft` (enumerate with `Material::ALL` / `Material::names()`).
- Reuse `PreparedAvatar` across animation frames; call `AvatarRenderer::from_wgpu(device, queue)` to share an existing `wgpu` device.

## 5. Integrate in Swift or Go

Both load the native Rust renderer and take the same JSON.

- SwiftUI (macOS 14+, iOS 17+): `BotAvatar(definition: json, material: .fluffy)`. Setup: https://github.com/orbiq-one/bot-mascot/blob/main/docs/swift.md
- Go (macOS): `mascot.New(mascot.Options{Definition: json, Material: mascot.Fluffy})`. Setup: https://github.com/orbiq-one/bot-mascot/blob/main/docs/go.md
