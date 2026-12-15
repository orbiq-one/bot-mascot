---
name: bot-mascot
description: Build, design, and integrate bot-mascot avatars (Rust + WASM port of Open Bot Avatar). Use when designing custom avatar JSON silhouettes, generating Bot Mascot Studio preview links, or integrating `@orbiq-one/bot-mascot` (TypeScript/WASM) or `bot-mascot-core`/`bot-mascot-render` (Rust).
---

# bot-mascot

Pick the branch that matches the task.

## 1. Design a custom avatar JSON

Read [`references/design-prompt.md`](references/design-prompt.md) before writing geometry — it defines the full proportion, winding, and eye-clearance contract.

Schema (geometry only — no colors, styles, or animation):

```json
{"version":1,"id":"slug","name":"Name","body":{"path":"M... Z"},"eyes":{"x":50,"y":46,"spacing":15,"scale":1}}
```

Hard checks before returning:
- ViewBox is `0 0 100 100`, y-down; keep all coordinates inside `8..92` (engine rejects outside `6..94`).
- `body.path` uses only `M L H V C S Q T A Z`, nonzero fill rule, clockwise outer silhouettes, counter-clockwise holes. Max 16 subpaths, 400 segments, 6000 chars.
- `eyes`: `scale` in `0.6..1.8`, `spacing >= 7 * scale`, both eyes + 1.2 margin on solid fill (leave ~4.5 clearance for 1.45× drawn eyes, happy arcs, and gaze travel).
- `version: 1`, `id` lowercase slug (`a-z`, `0-9`, inner `-`, 1–40 chars), `name` ≤ 40 printable chars.

Done when every rule in `references/design-prompt.md` holds and (if the repo or WASM is available) `validateAvatarJson` returns `{"ok":true,...}`.

## 2. Preview or share in Bot Mascot Studio

Studio URL: `https://orbiq-one.github.io/bot-mascot/`

Query parameters:
- `avatar=<id>` — built-in starter or gallery id (`mug`, `controller`, `barbell`, `sprout`, etc.).
- `def=<base64url>` — UTF-8 JSON encoded as unpadded base64url (raw URL-encoded JSON also works); validated on load and added to the user's saved avatars.
- `material=<name>` — `flat`, `fluffy` (default), `glass`, `matte`, `metal`.
- `color=<value>` — 3/6-digit hex (with or without `#`) or swatch name (`white`, `brown`, `red`, `orange`, `amber`, `green`, `teal`, `blue`, `purple`, `pink`, `gray`).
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
import { mountAvatar, fluffy, glass, matte, metal } from '@orbiq-one/bot-mascot/mount';

await initWasm();
const examples = JSON.parse(wasm.examplesJson());
const avatar = mountAvatar(wasm, hostElement, {
  definition: examples[0],
  material: metal, // 'flat' | fluffy | glass | matte | metal
  color: '#1f7cf2',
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
