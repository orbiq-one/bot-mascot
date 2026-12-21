/**
 * Thin WebGL2 renderer for `fluffy`, `glass`, `matte` and `metal` materials backed by Rust/WASM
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
export type OverlayShapeJson = {
    kind: 'mark';
    d: string;
    evenOdd: boolean;
    matrix: [number, number, number, number, number, number];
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
    backShapes: OverlayShapeJson[];
    frontShapes: OverlayShapeJson[];
}
export interface WasmMaterialSource {
    buildFluffyMesh(cell: number): FluffyMeshDataHandle;
    bakeGlassSdf(hiRes: boolean): GlassSdfDataHandle;
    bakeMetalSdf(hiRes: boolean): GlassSdfDataHandle;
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
    private metalEyeRegions;
    static tryCreate(): SharedWebGLRenderer | null;
    private constructor();
    private uploadEyes;
    private ensureFluffyGeo;
    private ensureGlassGeo;
    renderFluffy(source: WasmMaterialSource, dyeRampFn: (hex: string) => Uint8Array, frame: MaterialFramePayload, scale: number, finish?: 'fluffy' | 'matte'): {
        cx: number;
        cy: number;
        radius: number;
        pixels: number;
    };
    renderGlass(source: WasmMaterialSource, frame: MaterialFramePayload, scale: number): {
        cx: number;
        cy: number;
        radius: number;
        pixels: number;
    };
    renderMetal(source: WasmMaterialSource, frame: MaterialFramePayload, scale: number): {
        cx: number;
        cy: number;
        radius: number;
        pixels: number;
    };
}
export declare function compositeMaterialToCanvas(glRenderer: SharedWebGLRenderer, targetCanvas: HTMLCanvasElement, frame: MaterialFramePayload, coat: {
    cx: number;
    cy: number;
    radius: number;
}, pixels: number): void;
