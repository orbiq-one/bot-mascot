/* tslint:disable */
/* eslint-disable */

/**
 * Zero-JSON stateful avatar handle for fast 60+ FPS web animation.
 */
export class WasmAvatar {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Bake the 3D glass SDF (R16F u16 array) in Rust/WASM for direct WebGL2 3D texture upload.
     */
    bakeGlassSdfF16(hi_res: boolean): Uint16Array;
    /**
     * Build the 3D fluffy mesh (vertices, indices, roots) in Rust/WASM for direct WebGL2 upload.
     */
    buildFluffyMeshVerts(): Float32Array;
    constructor(definition_json: string, depth?: number | null);
    renderSvg(time_s: number): string;
    setColor(color?: string | null): void;
    setDefinition(definition_json: string): void;
    setDepth(depth?: number | null): void;
    setEyeColor(eye_color?: string | null): void;
    setMaterial(material: string): void;
    setMood(mood?: string | null): void;
    setReducedMotion(reduced: boolean): void;
    setState(state?: string | null): void;
    setView(has_view: boolean, yaw: number, pitch: number): void;
    /**
     * Zero-JSON, zero-copy hot path: step animator in Rust and paint directly onto browser Canvas2D!
     */
    stepAndPaintFlat(renderer: WasmAvatarRenderer, canvas: HTMLCanvasElement, now_ms: number, time_s: number, has_target: boolean, target_x: number, target_y: number, hold: boolean, pixels: number): void;
    stepAndPaintGpu(renderer: WasmAvatarRenderer, canvas: HTMLCanvasElement, now_ms: number, time_s: number, has_target: boolean, target_x: number, target_y: number, hold: boolean, pixels: number): void;
    stepFrameCount(now_ms: number, time_s: number, has_target: boolean, target_x: number, target_y: number, hold: boolean, pixels: number): number;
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
 * Compute the 96x1 RGBA OKLCH dye ramp for a hex color (used by WebGL2 fluffy shader).
 */
export function dyeRampRgba(color_hex: string): Uint8Array;

export function examplesJson(): string;

export function getExampleJson(id: string): string | undefined;

export function pointerGaze(px: number, py: number, left: number, top: number, width: number, height: number, origin_x: number, origin_y: number): Float64Array;

export function renderAvatarScene(definition_json: string, depth?: number | null): string;

export function renderAvatarSvg(definition_json: string, options_json?: string | null): string;

export function sceneFrameJson(definition_json: string, options_json?: string | null): string;

export function validateAvatarJson(json: string): string;

export function wasmMemoryBytes(): number;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_wasmavatar_free: (a: number, b: number) => void;
    readonly __wbg_wasmavatarrenderer_free: (a: number, b: number) => void;
    readonly avatarFrameJson: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly dyeRampRgba: (a: number, b: number) => [number, number];
    readonly examplesJson: () => [number, number];
    readonly getExampleJson: (a: number, b: number) => [number, number];
    readonly pointerGaze: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => [number, number];
    readonly renderAvatarScene: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly renderAvatarSvg: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly sceneFrameJson: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly validateAvatarJson: (a: number, b: number) => [number, number];
    readonly wasmMemoryBytes: () => number;
    readonly wasmavatar_bakeGlassSdfF16: (a: number, b: number) => [number, number];
    readonly wasmavatar_buildFluffyMeshVerts: (a: number) => [number, number];
    readonly wasmavatar_new: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly wasmavatar_renderSvg: (a: number, b: number) => [number, number];
    readonly wasmavatar_setColor: (a: number, b: number, c: number) => void;
    readonly wasmavatar_setDefinition: (a: number, b: number, c: number) => [number, number];
    readonly wasmavatar_setDepth: (a: number, b: number, c: number) => [number, number];
    readonly wasmavatar_setEyeColor: (a: number, b: number, c: number) => void;
    readonly wasmavatar_setMaterial: (a: number, b: number, c: number) => void;
    readonly wasmavatar_setMood: (a: number, b: number, c: number) => void;
    readonly wasmavatar_setReducedMotion: (a: number, b: number) => void;
    readonly wasmavatar_setState: (a: number, b: number, c: number) => void;
    readonly wasmavatar_setView: (a: number, b: number, c: number, d: number) => void;
    readonly wasmavatar_stepAndPaintFlat: (a: number, b: number, c: any, d: number, e: number, f: number, g: number, h: number, i: number, j: number) => [number, number];
    readonly wasmavatar_stepAndPaintGpu: (a: number, b: number, c: any, d: number, e: number, f: number, g: number, h: number, i: number, j: number) => [number, number];
    readonly wasmavatar_stepFrameCount: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => number;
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
