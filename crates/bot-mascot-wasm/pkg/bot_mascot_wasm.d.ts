/* tslint:disable */
/* eslint-disable */

/**
 * Pre-built 3D fluffy mesh and bounds for direct WebGL2 buffer upload.
 */
export class FluffyMeshData {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    readonly coarseCount: number;
    readonly coarseStart: number;
    readonly cx: number;
    readonly cy: number;
    readonly fineCount: number;
    readonly fineStart: number;
    readonly indices: Uint32Array;
    readonly radius: number;
    readonly roots: Float32Array;
    readonly rx: number;
    readonly ry: number;
    readonly rz: number;
    readonly vertices: Float32Array;
}

/**
 * Pre-baked 3D R16F glass SDF (mirrored front to back unless `twoSided`) for direct WebGL2 3D texture upload.
 */
export class GlassSdfData {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    readonly bottomY: number;
    readonly boxMin: Float32Array;
    readonly boxSpan: Float32Array;
    readonly cx: number;
    readonly cy: number;
    readonly dataF16: Uint16Array;
    readonly halfDepth: number;
    readonly nxy: number;
    readonly nz: number;
    readonly radius: number;
    readonly twoSided: boolean;
    readonly voxelStep: Float32Array;
}

/**
 * 3D volume for a custom vector mark (`?`, `zZz`, `♥`, etc.), matching native `bot-mascot-render`.
 */
export class MarkVolumeData {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    bakeGlassSdf(hi_res: boolean): GlassSdfData;
    bakeMetalSdf(hi_res: boolean): GlassSdfData;
    buildFluffyMesh(cell: number): FluffyMeshData;
    paintLayersJson(): string;
    readonly cx: number;
    readonly cy: number;
    readonly key: string;
    readonly scale: number;
}

/**
 * Zero-JSON stateful avatar handle for fast 60+ FPS web animation.
 */
export class WasmAvatar {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Bake the 3D glass SDF (R16F u16 array + bounds) in Rust/WASM for WebGL2 3D texture upload.
     */
    bakeGlassSdf(hi_res: boolean): GlassSdfData;
    /**
     * Bake the 3D metal SDF (same layout as [`Self::bake_glass_sdf`], metal fillet/dome tuning).
     */
    bakeMetalSdf(hi_res: boolean): GlassSdfData;
    /**
     * Build the 3D fluffy mesh (vertices, indices, roots, bounds) in Rust/WASM for WebGL2 upload.
     */
    buildFluffyMesh(cell: number): FluffyMeshData;
    cancelReaction(): void;
    constructor(definition_json: string, depth?: number | null);
    /**
     * The features and mouth behind the last material frame's `paintKey`, as seen from the front:
     * `[side, color, path][]`, bottom first; side 0 is the front, 1 the back.
     */
    paintLayersJson(): string;
    pet(now_ms: number, strength: number): void;
    poke(now_ms: number): void;
    renderSvg(time_s: number): string;
    setColor(color?: string | null): void;
    setDefinition(definition_json: string): void;
    setDepth(depth?: number | null): void;
    /**
     * `full` (default) or `simple`: whether a v2 definition's features and mouth are drawn.
     */
    setDetail(detail?: string | null): void;
    setEyeColor(eye_color?: string | null): void;
    setMaterial(material: string): void;
    setMood(mood?: string | null): void;
    setReducedMotion(reduced: boolean): void;
    setState(state?: string | null): void;
    setView(has_view: boolean, yaw: number, pitch: number): void;
    /**
     * Stable cache key for the current avatar shape + depth.
     */
    shapeKey(): string;
    /**
     * Zero-JSON, zero-copy hot path: step animator in Rust and paint directly onto browser Canvas2D!
     */
    stepAndPaintFlat(renderer: WasmAvatarRenderer, canvas: HTMLCanvasElement, now_ms: number, time_s: number, has_target: boolean, target_x: number, target_y: number, hold: boolean, pixels: number, bleed?: number | null): void;
    stepAndPaintGpu(renderer: WasmAvatarRenderer, canvas: HTMLCanvasElement, now_ms: number, time_s: number, has_target: boolean, target_x: number, target_y: number, hold: boolean, pixels: number, bleed?: number | null): void;
    stepFrameCount(now_ms: number, time_s: number, has_target: boolean, target_x: number, target_y: number, hold: boolean, pixels: number): number;
    /**
     * Step the animator and return all per-frame data needed by the thin WebGL2 fluffy/glass renderer.
     */
    stepMaterialFrameJson(now_ms: number, time_s: number, has_target: boolean, target_x: number, target_y: number, hold: boolean, pixels: number): string;
}

/**
 * Shared browser Canvas2D Path2D cache (replaces tiny-skia on the web with zero pixel copies).
 */
export class WasmAvatarRenderer {
    free(): void;
    [Symbol.dispose](): void;
    initGpu(): void;
    constructor();
}

export function avatarFrameJson(definition_json: string, options_json?: string | null): string;

/**
 * The static silhouette of a built-in avatar's id or a definition's JSON:
 * `{"outline": "M…Z", "eyes": [{"x", "y", "width", "height"}, …]}`.
 */
export function avatarSilhouetteJson(shape: string): string;

/**
 * The mesh of an upright capsule around the origin: a state mark's dot or bar.
 */
export function buildCapsuleMesh(radius: number, half_height: number, cell: number): FluffyMeshData;

export function buildMarkVolume(d: string, bx: number, by: number, bw: number, bh: number): MarkVolumeData | undefined;

/**
 * Compute the 96x1 RGBA OKLCH dye ramp for a hex color (used by WebGL2 fluffy shader).
 */
export function dyeRampRgba(color_hex: string): Uint8Array;

export function examplesJson(): string;

export function getExampleJson(id: string): string | undefined;

/**
 * Built-in material names as a JSON array, in display order.
 */
export function materialIdsJson(): string;

export function pointerGaze(px: number, py: number, left: number, top: number, width: number, height: number, origin_x: number, origin_y: number): Float64Array;

export function renderAvatarScene(definition_json: string, depth?: number | null): string;

export function renderAvatarSvg(definition_json: string, options_json?: string | null): string;

export function sceneFrameJson(definition_json: string, options_json?: string | null): string;

export function validateAvatarJson(json: string): string;

export function wasmMemoryBytes(): number;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_fluffymeshdata_free: (a: number, b: number) => void;
    readonly __wbg_glasssdfdata_free: (a: number, b: number) => void;
    readonly __wbg_markvolumedata_free: (a: number, b: number) => void;
    readonly __wbg_wasmavatar_free: (a: number, b: number) => void;
    readonly __wbg_wasmavatarrenderer_free: (a: number, b: number) => void;
    readonly avatarFrameJson: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly avatarSilhouetteJson: (a: number, b: number) => [number, number, number, number];
    readonly buildCapsuleMesh: (a: number, b: number, c: number) => number;
    readonly buildMarkVolume: (a: number, b: number, c: number, d: number, e: number, f: number) => number;
    readonly dyeRampRgba: (a: number, b: number) => [number, number];
    readonly examplesJson: () => [number, number];
    readonly fluffymeshdata_coarseCount: (a: number) => number;
    readonly fluffymeshdata_coarseStart: (a: number) => number;
    readonly fluffymeshdata_cx: (a: number) => number;
    readonly fluffymeshdata_cy: (a: number) => number;
    readonly fluffymeshdata_fineCount: (a: number) => number;
    readonly fluffymeshdata_fineStart: (a: number) => number;
    readonly fluffymeshdata_indices: (a: number) => [number, number];
    readonly fluffymeshdata_radius: (a: number) => number;
    readonly fluffymeshdata_roots: (a: number) => [number, number];
    readonly fluffymeshdata_rx: (a: number) => number;
    readonly fluffymeshdata_ry: (a: number) => number;
    readonly fluffymeshdata_rz: (a: number) => number;
    readonly fluffymeshdata_vertices: (a: number) => [number, number];
    readonly getExampleJson: (a: number, b: number) => [number, number];
    readonly glasssdfdata_bottomY: (a: number) => number;
    readonly glasssdfdata_boxMin: (a: number) => [number, number];
    readonly glasssdfdata_boxSpan: (a: number) => [number, number];
    readonly glasssdfdata_cx: (a: number) => number;
    readonly glasssdfdata_cy: (a: number) => number;
    readonly glasssdfdata_dataF16: (a: number) => [number, number];
    readonly glasssdfdata_halfDepth: (a: number) => number;
    readonly glasssdfdata_nxy: (a: number) => number;
    readonly glasssdfdata_nz: (a: number) => number;
    readonly glasssdfdata_radius: (a: number) => number;
    readonly glasssdfdata_twoSided: (a: number) => number;
    readonly glasssdfdata_voxelStep: (a: number) => [number, number];
    readonly markvolumedata_bakeGlassSdf: (a: number, b: number) => number;
    readonly markvolumedata_bakeMetalSdf: (a: number, b: number) => number;
    readonly markvolumedata_buildFluffyMesh: (a: number, b: number) => number;
    readonly markvolumedata_cx: (a: number) => number;
    readonly markvolumedata_cy: (a: number) => number;
    readonly markvolumedata_key: (a: number) => [number, number];
    readonly markvolumedata_paintLayersJson: (a: number) => [number, number];
    readonly markvolumedata_scale: (a: number) => number;
    readonly materialIdsJson: () => [number, number];
    readonly pointerGaze: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => [number, number];
    readonly renderAvatarScene: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly renderAvatarSvg: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly sceneFrameJson: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly validateAvatarJson: (a: number, b: number) => [number, number];
    readonly wasmMemoryBytes: () => number;
    readonly wasmavatar_bakeGlassSdf: (a: number, b: number) => number;
    readonly wasmavatar_bakeMetalSdf: (a: number, b: number) => number;
    readonly wasmavatar_buildFluffyMesh: (a: number, b: number) => number;
    readonly wasmavatar_cancelReaction: (a: number) => void;
    readonly wasmavatar_new: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly wasmavatar_paintLayersJson: (a: number) => [number, number];
    readonly wasmavatar_pet: (a: number, b: number, c: number) => void;
    readonly wasmavatar_poke: (a: number, b: number) => void;
    readonly wasmavatar_renderSvg: (a: number, b: number) => [number, number];
    readonly wasmavatar_setColor: (a: number, b: number, c: number) => void;
    readonly wasmavatar_setDefinition: (a: number, b: number, c: number) => [number, number];
    readonly wasmavatar_setDepth: (a: number, b: number, c: number) => [number, number];
    readonly wasmavatar_setDetail: (a: number, b: number, c: number) => void;
    readonly wasmavatar_setEyeColor: (a: number, b: number, c: number) => void;
    readonly wasmavatar_setMaterial: (a: number, b: number, c: number) => void;
    readonly wasmavatar_setMood: (a: number, b: number, c: number) => void;
    readonly wasmavatar_setReducedMotion: (a: number, b: number) => void;
    readonly wasmavatar_setState: (a: number, b: number, c: number) => void;
    readonly wasmavatar_setView: (a: number, b: number, c: number, d: number) => void;
    readonly wasmavatar_shapeKey: (a: number) => [number, number];
    readonly wasmavatar_stepAndPaintFlat: (a: number, b: number, c: any, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number) => [number, number];
    readonly wasmavatar_stepAndPaintGpu: (a: number, b: number, c: any, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number) => [number, number];
    readonly wasmavatar_stepFrameCount: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => number;
    readonly wasmavatar_stepMaterialFrameJson: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => [number, number];
    readonly wasmavatarrenderer_initGpu: (a: number) => [number, number];
    readonly wasmavatarrenderer_new: () => number;
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
