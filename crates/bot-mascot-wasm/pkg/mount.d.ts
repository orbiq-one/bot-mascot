/**
 * Drop-in `mountAvatar` TypeScript wrapper backed by `bot-mascot-wasm`.
 * Uses Canvas2D for `flat` and `soft`, and a shared WebGL2 shader driver for the other materials.
 */
import { type FluffyMeshDataHandle, type GlassSdfDataHandle } from './webgl';
export type AvatarState = 'idle' | 'thinking' | 'working' | 'waiting' | 'blocked' | 'done';
export type AvatarMood = 'neutral' | 'happy';
export interface AvatarFeature {
    id: string;
    path: string;
    /** A `palette` name, or `body`. */
    fill: string;
    /** How far it stands out from what it sits on, 0..8 viewBox units. */
    raise?: number;
}
export interface AvatarDefinition {
    /** 2 allows `palette`, `features` and `mouth`. */
    version: 1 | 2;
    id: string;
    name: string;
    body: {
        path: string;
    };
    eyes: {
        x: number;
        y: number;
        spacing: number;
        scale: number;
    };
    /** Named hex colors; `body` is the avatar's own color, used when no `color` option is given. */
    palette?: Record<string, string>;
    features?: AvatarFeature[];
    mouth?: {
        x: number;
        y: number;
        width: number;
    };
}
/** `simple` draws the body and eyes alone. */
export type AvatarDetail = 'full' | 'simple';
export interface MaterialToken {
    readonly id: 'fluffy' | 'glass' | 'matte' | 'metal' | 'soft';
}
export declare const fluffy: MaterialToken;
export declare const glass: MaterialToken;
export declare const matte: MaterialToken;
export declare const metal: MaterialToken;
/** Shaded from within, always seen from the front. */
export declare const soft: MaterialToken;
export type AvatarMaterial = 'flat' | MaterialToken;
export interface AvatarOptions {
    definition: AvatarDefinition;
    color?: string;
    eyeColor?: string;
    state?: AvatarState;
    mood?: AvatarMood;
    followPointer?: boolean;
    lookAt?: {
        x: number;
        y: number;
    } | null;
    holdGaze?: boolean;
    view?: {
        yaw: number;
        pitch: number;
    };
    depth?: number;
    reducedMotion?: boolean | 'system';
    material?: AvatarMaterial;
    still?: boolean;
    detail?: AvatarDetail;
    label?: string;
}
export interface MountedAvatar {
    update(partial: Partial<AvatarOptions>): void;
    destroy(): void;
}
export interface WasmAvatarHandle {
    setDefinition(definitionJson: string): void;
    setDepth(depth?: number): void;
    setColor(color?: string): void;
    setEyeColor(eyeColor?: string): void;
    setState(state?: string): void;
    setMood(mood?: string): void;
    setView(hasView: boolean, yaw: number, pitch: number): void;
    setReducedMotion(reduced: boolean): void;
    setMaterial(material: string): void;
    setDetail(detail?: string): void;
    renderSvg(timeS: number): string;
    stepAndPaintFlat(renderer: unknown, canvas: HTMLCanvasElement, nowMs: number, timeS: number, hasTarget: boolean, targetX: number, targetY: number, hold: boolean, pixels: number): void;
    buildFluffyMesh(cell: number): FluffyMeshDataHandle;
    bakeGlassSdf(hiRes: boolean): GlassSdfDataHandle;
    bakeMetalSdf(hiRes: boolean): GlassSdfDataHandle;
    paintLayersJson(): string;
    stepMaterialFrameJson(nowMs: number, timeS: number, hasTarget: boolean, targetX: number, targetY: number, hold: boolean, pixels: number): string;
    stepAndPaintGpu(renderer: unknown, canvas: HTMLCanvasElement, nowMs: number, timeS: number, hasTarget: boolean, targetX: number, targetY: number, hold: boolean, pixels: number): void | Promise<void>;
    free(): void;
}
export interface WasmBindings {
    buildCapsuleMesh(radius: number, halfHeight: number, cell: number): FluffyMeshDataHandle;
    avatarSilhouetteJson(shape: string): string;
    dyeRampRgba(colorHex: string): Uint8Array;
    pointerGaze(px: number, py: number, left: number, top: number, width: number, height: number, originX: number, originY: number): Float64Array | number[];
    WasmAvatar: new (definitionJson: string, depth?: number) => WasmAvatarHandle;
    WasmAvatarRenderer: new () => {
        initGpu(): void | Promise<void>;
        free(): void;
    };
}
export interface AvatarSilhouette {
    /** Closed, non-overlapping subpaths as SVG path data: absolute M, L, Q, C and Z only. */
    outline: string;
    /** The left and right eye: open, neutral, and as the definition sizes them. */
    eyes: {
        x: number;
        y: number;
        width: number;
        height: number;
    }[];
}
/**
 * The static silhouette of a built-in avatar (by id) or a definition, in the 0 0 100 100 viewBox:
 * its body merged into one outline, and its resting eyes. Needs no DOM or canvas.
 * Throws an `Error` for an unknown id or an invalid definition.
 */
export declare function avatarSilhouette(wasm: Pick<WasmBindings, 'avatarSilhouetteJson'>, shape: string | AvatarDefinition): AvatarSilhouette;
/**
 * Mount a live or still avatar into `element` using the zero-JSON Rust/WASM renderer.
 */
export declare function mountAvatar(wasm: WasmBindings, element: HTMLElement, initial: AvatarOptions): MountedAvatar;
