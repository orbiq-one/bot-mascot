# `bot-mascot` — Architecture Specification

> Source of truth for the `bot-mascot` engine. Significant deviations from this document should be recorded as ADRs under `docs/adr/`.

A cross-platform, GPU-accelerated, reactive mascot engine in Rust (`wgpu` + WGSL) with a clean-slate portable JSON format, semantic face rigs, layered typed-composition animation, and idiomatic bindings for Web, Apple (SwiftUI/UIKit/AppKit), and Android (Kotlin/Compose).

---

## 1. Geometric Primitive & Separation of Definition vs. Rendering

- **Hybrid Authoring Schema**: Every part declares a typed `Shape` — either:
  - **2D-inflated shapes**: `path` (SVG path + inflation mode `slab` or `revolve`), plus ergonomic shorthands (`ellipse`, `roundedRect`).
  - **Native 3D primitives**: `sphere`, `capsule`, `torus`, `roundedBox`.
- **Unified Internal Compilation**: `mascot-core` compiles all shapes into a renderer-agnostic `CompiledMascot` (`Arc`-shareable). Geometry compilation is isolated from the scene graph so future composite/CSG shapes can be added without modifying hierarchy, physics, or animation.
- **On-Demand Geometric Views**: Triangle meshes are compiled eagerly; volumetric representations (e.g., 3D SDF fields for `glass`) are prepared lazily when a material requires them.

---

## 2. Coordinates, Composition, Secondary Motion & Semantic Face Rig

### Coordinate Spaces
| Space | Convention | Notes |
|---|---|---|
| **Mascot space** | `0..100` soft framing reference, Y-down, `+Z` toward viewer | SVG-compatible; `0..100` is **not** a hard clip boundary so accessories, floating elements, and animations can extend freely |
| **Part-local space** | Origin at the part's pivot | Used for local transforms and spring rotation |
| **Engine internal space** | Right-handed, Y-up | Engine convention for simulation & rendering |

### Hierarchy & Three Attachment Mechanisms
Every part may reference an optional `parent` (DAG validated; cycles rejected) using one of three mechanisms:
1. **Direct positioning**: Explicit position/rotation in mascot or parent-local space.
2. **Named anchors**: Parts declare named attachment anchors (e.g., `head:top`, `head:face`, `head:ear_l`) so accessories (hats, glasses, badges) are interchangeable across mascots.
3. **Automatic surface projection**: `{ type: "surface", direction, uv, offset, alignToNormal }` with deterministic rules for:
   - **Multi-hits**: Select outermost intersection along the incoming ray (`-direction`).
   - **Ray miss**: Fall back to parent bounding-box surface along `direction` and emit a non-fatal validation warning.

### Secondary Motion
- Supports both simple presets and explicit physical parameters (`{ stiffness, damping, mass }` in SI-like units).
- Fixed-timestep sub-stepped simulation (frame-rate independent), with capped catch-up steps after suspension.
- Respects reduced-motion policy *before* simulation runs.

### Face as a Semantic Rig
- First-class semantic rig supporting independently configurable `eyes[]` (cyclops, pair, multi-eye, asymmetric), `mouth`, `brows[]`, and `cheeks[]` (or `face: null`).
- Animation outputs semantic channels (`gaze`, `blink`, `squint`, `smile`, `mouthOpen`, `browTilt`, `blush`); the face rig translates those into concrete feature geometry.

### CSG / Smooth Blending
- Deferred from v1. 2D path holes (CCW winding) + native `torus` cover rings, glasses, and cutouts in v1, while the geometry compiler boundary stays open for future composite shapes.

---

## 3. Motion, State & Reactivity Model

### Three-Tier Object Model
```rust
struct MascotDefinition { /* Immutable portable JSON specification */ }
struct CompiledMascot   { /* Shared Arc<...> geometry, anchors, SDFs, compiled recipes */ }
struct MascotInstance   { /* Per-instance state, physics, input, overrides, RNG seed, clock */ }
```

### Layered Semantic Pose Pipeline & Typed Channel Composition
Every channel has an explicit composition strategy so layers never conflict:

| Channel | Composition Strategy |
|---|---|
| Position | Additive offsets |
| Rotation | Quaternion composition |
| Squash / stretch | Multiplicative |
| Gaze | Weighted interpolation |
| Blink | Maximum |
| Expression (`smile`, `mouthOpen`, `browTilt`, `blush`, `squint`) | Weighted interpolation |
| Visibility | Priority-based override |

**Deterministic evaluation order**:
1. **State** — Persistent base activity & posture (`idle`, `thinking`, `working`, `waiting`, `blocked`, `done`, `listening`, `sleeping`, or custom recipes), smoothly cross-faded.
2. **Mood** — Persistent emotional bias (`neutral`, `happy`, `curious`, `focused`, `surprised`, `sleepy`).
3. **Reactivity** — Pointer tracking, hover, press-hold, drag, and tap/poke detection.
4. **Reactions** — Transient one-shot impulses (`celebrate`, `nod`, `shake`, `startle`, `wink`, `poke`).
5. **Micro-life** — Procedural blinking, breathing, and idle saccades (driven by per-instance deterministic seed).
6. **External overrides** — Host-driven channels (e.g., audio `mouthOpen`) with explicit TTL / release mechanism.
7. **Reduced-motion policy** — Suppresses/calms unwanted motion *before* secondary physics.
8. **Secondary physics** — Fixed-timestep spring propagation to child parts.
9. **Constraints** — Final pose validation and safe-bound clamping.

### Leak-Free Input Model
Hosts convert native coordinates into **mascot-local coordinates** (allowing values outside `[-1, 1]` for off-widget gaze tracking) and pass:
- `pointer_id: u64`
- `pointer_type: PointerType` (`Mouse | Touch | Pen`)
- `timestamp_ms: f64` (monotonic)
- `x: f32, y: f32`

Rust owns press-hold, tap, rapid-poke, and drag interpretation — respecting touch (no hover), pen, and multitouch isolation.

### Declarative Animation Vocabulary (No Scripting in v1)
JSON-serializable recipes composed of:
- **Oscillators** (continuous cyclic motion)
- **Keyframes** (structured sequences)
- **Envelopes** (attack/hold/decay for transient reactions)
- **Easing functions** (transitions)
- **Seeded noise** (organic variation)

### Power Discipline & Determinism
```rust
pub struct TickResult {
    pub needs_redraw: bool,
    pub needs_continuous_ticks: bool,
    pub next_wake_ms: Option<u32>,
}
```
- Shared frame scheduler per host, offscreen suspension, capped physics catch-up steps, configurable FPS limit, decoupled simulation ticks vs. GPU redraws, deterministic per-instance seed + monotonic simulation clock.

---

## 4. Material, Lighting & Look Contract

### Color & 6-Level Material Resolution Precedence
Palette tokens (`$primary`, `$accent`, `$eyes`) resolve internally to **linear RGBA**. Changing colors or material parameters never triggers geometry recompilation (material-specific GPU resources like SDF volumes are prepared lazily).

| Priority | Material Source |
|---|---|
| 1 | `ForceAll` runtime override |
| 2 | Per-part runtime override |
| 3 | Explicit part material in definition |
| 4 | Runtime base material |
| 5 | Definition base material |
| 6 | Engine default (`flat`) |

### Shared Contract, Material-Specific GPU Resources
All materials consume `CompiledMascot + ResolvedPose + LightingEnvironment` (shared studio lighting: ambient, directional, rim, exposure), while owning their own GPU resources:
- **`flat`**: Triangle mesh + analytic SDF face projection.
- **`fluffy`**: Triangle mesh + instanced fur shells + reduced fur density around facial features.
- **`glass`**: Triangle mesh + lazily baked 3D SDF volume + depth/occlusion-integrated facial features.
- **CPU SVG (`mascot-core`)**: Vector paths derived from projected mesh silhouettes + semantic face geometry.

### Capabilities, Quality & Fallback
Separated cleanly into:
- **`RenderCapabilities`**: What the active GPU/backend actually supports (acknowledging WebGL2 as a downlevel target).
- **`QualityTier`**: Permitted computational budget (`Low | Medium | High | Auto`).
- **`FallbackPolicy`**: Behavior when a requested material is unsupported.

Internal premultiplied alpha convention; presentation layer negotiates native surface alpha mode and color format. Custom material registration seam stays **internal** in v1 until `flat`, `fluffy`, and `glass` prove the abstraction.

### 4-Layer Verification
1. **Core unit tests** (geometry, attachment rules, pose composition, material resolution).
2. **Controlled golden PNG snapshots** (fixed backend/seed/clock).
3. **Cross-platform tolerance-based snapshots** (consistent visual identity across GPUs).
4. **Performance benchmarks** (frame time, GPU memory, init time).
All visual tests run at **24, 64, 128, and 512 px** against **white, black, and colored backgrounds**.

---

## 5. Cross-Platform Integration Boundary

### Runtime, Viewport & Instance Ownership
- **`MascotRuntime`** (per GPU context — default shared, multiple supported for isolation and testing): Owns `wgpu` device/queue, pipelines, and `CompiledMascot` GPU resource caches. Supports **batched rendering** across multiple viewports/instances.
- **`MascotViewport`** (1 per visible surface): Owns OS/canvas surface, negotiated format/alpha, DPR, and `attach_surface` / `resize` / `detach_surface`.
- **`MascotInstance`**: Pure simulation handle, independent of GPU surfaces.

### Explicit Thread Ownership & Failure Recovery
- **UI/Main thread**: Native surface creation/attach/resize/detach, OS event collection (`PointerEvent`, reduced-motion, visibility).
- **Render/Worker thread** (or unified main thread on Web): GPU resource upload and batched rendering.
- **Surface loss ≠ Device loss**: Surface recreation never resets `MascotInstance` simulation. Device loss rebuilds GPU pipelines and buffers lazily from retained CPU-side `CompiledMascot` assets.
- **Explicit disposal + RAII fallback**: Bindings expose deterministic `destroy()` / lifecycle unmount hooks, AND Rust `Drop` releases all resources safely.
- **WebGL context conservation**: Shared offscreen GPU rendering + 2D canvas blit path for multi-mascot pages under WebGL2.
- **Zero panics across FFI/WASM**: All fallible boundaries return structured `MascotError`.
