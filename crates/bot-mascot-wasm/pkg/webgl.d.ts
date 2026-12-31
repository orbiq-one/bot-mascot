/**
 * Thin WebGL2 renderer for `fluffy`, `glass`, and `metal` materials backed by Rust/WASM
 * geometry, 3D mesh, OKLCH dye ramp, and 3D R16F SDF baking.
 *
 * Uses a single shared offscreen WebGL2 context across all avatars on the page.
 */
export interface FluffyMeshDataHandle {
    readonly vertices: Float32Array;
    readonly indices: Uint32Array;
    readonly roots: Float32Array;
    readonly coarseStart: number;
    readonly coarseCount: number;
    readonly fineStart: number;
    readonly fineCount: number;
    readonly cx: number;
    readonly cy: number;
    readonly rx: number;
    readonly ry: number;
    readonly rz: number;
    readonly radius: number;
    free(): void;
}
export interface GlassSdfDataHandle {
    readonly dataF16: Uint16Array;
    readonly nxy: number;
    readonly nz: number;
    readonly boxMin: Float32Array;
    readonly boxSpan: Float32Array;
    readonly voxelStep: Float32Array;
    readonly cx: number;
    readonly cy: number;
    readonly bottomY: number;
    readonly radius: number;
    readonly halfDepth: number;
    /** The field spans both sides of the body instead of mirroring the front. */
    readonly twoSided: boolean;
    free(): void;
}
export type EyeMarkJson = {
    shape: 'pill';
    x: number;
    y: number;
    width: number;
    height: number;
    radius: number;
} | {
    shape: 'arc';
    d: string;
    strokeWidth: number;
} | {
    shape: 'path';
    d: string;
};
export interface MaterialEyeInfo {
    key: string;
    cx: number;
    cy: number;
    w: number;
    h: number;
    span: number;
    ez: number;
    dx: number;
    dy: number;
    mark: EyeMarkJson;
}
export interface MarkVolumeDataHandle extends WasmMaterialSource {
    readonly scale: number;
    readonly cx: number;
    readonly cy: number;
    readonly key: string;
    free(): void;
}
export type OverlayShapeJson = {
    kind: 'mark';
    d: string;
    evenOdd: boolean;
    matrix: [number, number, number, number, number, number];
    capsule?: [number, number];
    box?: [number, number, number, number];
    fill?: string;
} | {
    kind: 'ribbon';
    d: string;
    matrix: [number, number, number, number, number, number];
    x1: number;
    y1: number;
    x2: number;
    y2: number;
    stops: string[];
    points: [number, number][];
};
export interface MaterialFramePayload {
    shapeKey: string;
    root: [number, number, number, number, number, number];
    color: string;
    ink: string;
    colorRgb: [number, number, number];
    inkRgb: [number, number, number];
    view: [number, number, number, number, number, number, number, number, number];
    surfaceScale: number;
    eyes: MaterialEyeInfo[];
    /** Names the features and mouth to project onto the front; absent when there are none. */
    paintKey?: string;
    /** x, y, half width, sag, opening and lip radius of the mouth. */
    mouth?: [number, number, number, number, number, number];
    /** Draw a state mark of this radius and half height around the origin instead of the body. */
    capsule?: {
        radius: number;
        halfHeight: number;
    };
    backShapes: OverlayShapeJson[];
    frontShapes: OverlayShapeJson[];
}
export interface WasmMaterialSource {
    buildFluffyMesh(cell: number): FluffyMeshDataHandle;
    bakeGlassSdf(hiRes: boolean): GlassSdfDataHandle;
    bakeMetalSdf(hiRes: boolean): GlassSdfDataHandle;
    /** The drawing behind the last frame's `paintKey`: `[side, color, path][]`, bottom first; side 0 is the front. */
    paintLayersJson(): string;
}
export type GpuMaterial = 'fluffy' | 'glass' | 'metal';
/** What the GPU materials need from the WASM module besides an avatar. */
export interface MaterialBindings {
    dyeRampRgba(colorHex: string): Uint8Array;
    buildCapsuleMesh(radius: number, halfHeight: number, cell: number): FluffyMeshDataHandle;
    buildMarkVolume?(d: string, bx: number, by: number, bw: number, bh: number): MarkVolumeDataHandle | undefined;
}
export declare class SharedWebGLRenderer {
    readonly canvas: HTMLCanvasElement;
    readonly gl: WebGL2RenderingContext;
    private fluffyProg;
    private glassProg;
    private glassVao;
    private metalProg;
    private metalLocs;
    private pileTex;
    private brushedTex;
    private eyeTex;
    private dyeTex;
    private fluffyLocs;
    private glassLocs;
    private fluffyCache;
    private glassCache;
    private metalCache;
    private socketCache;
    private uploadedContours;
    private uploadedDye;
    private noField;
    private marks;
    private paintMaps;
    private paintCanvas;
    private metalEyeRegions;
    static tryCreate(): SharedWebGLRenderer | null;
    private constructor();
    /** Bind a frame's features and mouth to a texture unit; the mip level to read, or -1 without any. */
    private bindPaint;
    private drawPaint;
    private uploadEyes;
    private ensureFluffyGeo;
    /** A capsule's distance is computed in the shader, so there is nothing to bake. */
    private capsuleGeo;
    /** Draw an avatar, or the capsule a frame asks for, in one of the GPU materials. */
    render(material: GpuMaterial, source: WasmMaterialSource, wasm: MaterialBindings, frame: MaterialFramePayload, scale: number): {
        cx: number;
        cy: number;
        radius: number;
        pixels: number;
    };
    /** A dot or bar in the avatar's material. Marks face front, so one drawing serves every frame. */
    private markSprite;
    private outlineMarkSprite;
    /** Paint a mark under the context's transform in the active 3D GPU material. */
    paintMark(ctx: CanvasRenderingContext2D, mark: Extract<OverlayShapeJson, {
        kind: 'mark';
    }>, material: GpuMaterial, source: WasmMaterialSource, wasm: MaterialBindings, body: MaterialFramePayload, scale: number): boolean;
    private ensureGlassGeo;
    private renderFluffy;
    private renderGlass;
    private renderMetal;
}
/** Draw a frame in a GPU material: the body, and whatever goes behind and in front of it. */
export declare function paintMaterialFrame(glRenderer: SharedWebGLRenderer, targetCanvas: HTMLCanvasElement, material: GpuMaterial, source: WasmMaterialSource, wasm: MaterialBindings, frame: MaterialFramePayload, pixels: number, bleed?: number): void;
