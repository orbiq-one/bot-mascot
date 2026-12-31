/* @ts-self-types="./bot_mascot_wasm.d.ts" */

/**
 * Pre-built 3D fluffy mesh and bounds for direct WebGL2 buffer upload.
 */
export class FluffyMeshData {
    static __wrap(ptr) {
        const obj = Object.create(FluffyMeshData.prototype);
        obj.__wbg_ptr = ptr;
        FluffyMeshDataFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        FluffyMeshDataFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_fluffymeshdata_free(ptr, 0);
    }
    /**
     * @returns {number}
     */
    get coarseCount() {
        const ret = wasm.fluffymeshdata_coarseCount(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @returns {number}
     */
    get coarseStart() {
        const ret = wasm.fluffymeshdata_coarseStart(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @returns {number}
     */
    get cx() {
        const ret = wasm.fluffymeshdata_cx(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {number}
     */
    get cy() {
        const ret = wasm.fluffymeshdata_cy(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {number}
     */
    get fineCount() {
        const ret = wasm.fluffymeshdata_fineCount(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @returns {number}
     */
    get fineStart() {
        const ret = wasm.fluffymeshdata_fineStart(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @returns {Uint32Array}
     */
    get indices() {
        const ret = wasm.fluffymeshdata_indices(this.__wbg_ptr);
        var v1 = getArrayU32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * @returns {number}
     */
    get radius() {
        const ret = wasm.fluffymeshdata_radius(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {Float32Array}
     */
    get roots() {
        const ret = wasm.fluffymeshdata_roots(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * @returns {number}
     */
    get rx() {
        const ret = wasm.fluffymeshdata_rx(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {number}
     */
    get ry() {
        const ret = wasm.fluffymeshdata_ry(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {number}
     */
    get rz() {
        const ret = wasm.fluffymeshdata_rz(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {Float32Array}
     */
    get vertices() {
        const ret = wasm.fluffymeshdata_vertices(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
}
if (Symbol.dispose) FluffyMeshData.prototype[Symbol.dispose] = FluffyMeshData.prototype.free;

/**
 * Pre-baked 3D R16F glass SDF (mirrored front to back unless `twoSided`) for direct WebGL2 3D texture upload.
 */
export class GlassSdfData {
    static __wrap(ptr) {
        const obj = Object.create(GlassSdfData.prototype);
        obj.__wbg_ptr = ptr;
        GlassSdfDataFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        GlassSdfDataFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_glasssdfdata_free(ptr, 0);
    }
    /**
     * @returns {number}
     */
    get bottomY() {
        const ret = wasm.glasssdfdata_bottomY(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {Float32Array}
     */
    get boxMin() {
        const ret = wasm.glasssdfdata_boxMin(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * @returns {Float32Array}
     */
    get boxSpan() {
        const ret = wasm.glasssdfdata_boxSpan(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * @returns {number}
     */
    get cx() {
        const ret = wasm.glasssdfdata_cx(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {number}
     */
    get cy() {
        const ret = wasm.glasssdfdata_cy(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {Uint16Array}
     */
    get dataF16() {
        const ret = wasm.glasssdfdata_dataF16(this.__wbg_ptr);
        var v1 = getArrayU16FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 2, 2);
        return v1;
    }
    /**
     * @returns {number}
     */
    get halfDepth() {
        const ret = wasm.glasssdfdata_halfDepth(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {number}
     */
    get nxy() {
        const ret = wasm.glasssdfdata_nxy(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @returns {number}
     */
    get nz() {
        const ret = wasm.glasssdfdata_nz(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @returns {number}
     */
    get radius() {
        const ret = wasm.glasssdfdata_radius(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {boolean}
     */
    get twoSided() {
        const ret = wasm.glasssdfdata_twoSided(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * @returns {Float32Array}
     */
    get voxelStep() {
        const ret = wasm.glasssdfdata_voxelStep(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
}
if (Symbol.dispose) GlassSdfData.prototype[Symbol.dispose] = GlassSdfData.prototype.free;

/**
 * 3D volume for a custom vector mark (`?`, `zZz`, `♥`, etc.), matching native `bot-mascot-render`.
 */
export class MarkVolumeData {
    static __wrap(ptr) {
        const obj = Object.create(MarkVolumeData.prototype);
        obj.__wbg_ptr = ptr;
        MarkVolumeDataFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        MarkVolumeDataFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_markvolumedata_free(ptr, 0);
    }
    /**
     * @param {boolean} hi_res
     * @returns {GlassSdfData}
     */
    bakeGlassSdf(hi_res) {
        const ret = wasm.markvolumedata_bakeGlassSdf(this.__wbg_ptr, hi_res);
        return GlassSdfData.__wrap(ret);
    }
    /**
     * @param {boolean} hi_res
     * @returns {GlassSdfData}
     */
    bakeMetalSdf(hi_res) {
        const ret = wasm.markvolumedata_bakeMetalSdf(this.__wbg_ptr, hi_res);
        return GlassSdfData.__wrap(ret);
    }
    /**
     * @param {number} cell
     * @returns {FluffyMeshData}
     */
    buildFluffyMesh(cell) {
        const ret = wasm.markvolumedata_buildFluffyMesh(this.__wbg_ptr, cell);
        return FluffyMeshData.__wrap(ret);
    }
    /**
     * @returns {number}
     */
    get cx() {
        const ret = wasm.markvolumedata_cx(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {number}
     */
    get cy() {
        const ret = wasm.markvolumedata_cy(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {string}
     */
    get key() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.markvolumedata_key(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @returns {string}
     */
    paintLayersJson() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.markvolumedata_paintLayersJson(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @returns {number}
     */
    get scale() {
        const ret = wasm.markvolumedata_scale(this.__wbg_ptr);
        return ret;
    }
}
if (Symbol.dispose) MarkVolumeData.prototype[Symbol.dispose] = MarkVolumeData.prototype.free;

/**
 * Zero-JSON stateful avatar handle for fast 60+ FPS web animation.
 */
export class WasmAvatar {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmAvatarFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmavatar_free(ptr, 0);
    }
    /**
     * Bake the 3D glass SDF (R16F u16 array + bounds) in Rust/WASM for WebGL2 3D texture upload.
     * @param {boolean} hi_res
     * @returns {GlassSdfData}
     */
    bakeGlassSdf(hi_res) {
        const ret = wasm.wasmavatar_bakeGlassSdf(this.__wbg_ptr, hi_res);
        return GlassSdfData.__wrap(ret);
    }
    /**
     * Bake the 3D metal SDF (same layout as [`Self::bake_glass_sdf`], metal fillet/dome tuning).
     * @param {boolean} hi_res
     * @returns {GlassSdfData}
     */
    bakeMetalSdf(hi_res) {
        const ret = wasm.wasmavatar_bakeMetalSdf(this.__wbg_ptr, hi_res);
        return GlassSdfData.__wrap(ret);
    }
    /**
     * Build the 3D fluffy mesh (vertices, indices, roots, bounds) in Rust/WASM for WebGL2 upload.
     * @param {number} cell
     * @returns {FluffyMeshData}
     */
    buildFluffyMesh(cell) {
        const ret = wasm.wasmavatar_buildFluffyMesh(this.__wbg_ptr, cell);
        return FluffyMeshData.__wrap(ret);
    }
    cancelReaction() {
        wasm.wasmavatar_cancelReaction(this.__wbg_ptr);
    }
    /**
     * @param {string} definition_json
     * @param {number | null} [depth]
     */
    constructor(definition_json, depth) {
        const val2 = +(isLikeNone(depth) ? 0 : depth);
        const ptr0 = passStringToWasm0(definition_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.wasmavatar_new(ptr0, len0, !isLikeNone(depth), val2);
        if (ret[2]) {
            throw takeFromExternrefTable0(ret[1]);
        }
        this.__wbg_ptr = ret[0];
        WasmAvatarFinalization.register(this, this.__wbg_ptr, this);
        return this;
    }
    /**
     * The features and mouth behind the last material frame's `paintKey`, as seen from the front:
     * `[side, color, path][]`, bottom first; side 0 is the front, 1 the back.
     * @returns {string}
     */
    paintLayersJson() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.wasmavatar_paintLayersJson(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @param {number} now_ms
     * @param {number} strength
     */
    pet(now_ms, strength) {
        wasm.wasmavatar_pet(this.__wbg_ptr, now_ms, strength);
    }
    /**
     * @param {number} now_ms
     */
    poke(now_ms) {
        wasm.wasmavatar_poke(this.__wbg_ptr, now_ms);
    }
    /**
     * @param {number} time_s
     * @returns {string}
     */
    renderSvg(time_s) {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.wasmavatar_renderSvg(this.__wbg_ptr, time_s);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @param {string | null} [color]
     */
    setColor(color) {
        var ptr0 = isLikeNone(color) ? 0 : passStringToWasm0(color, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        var len0 = WASM_VECTOR_LEN;
        wasm.wasmavatar_setColor(this.__wbg_ptr, ptr0, len0);
    }
    /**
     * @param {string} definition_json
     */
    setDefinition(definition_json) {
        const ptr0 = passStringToWasm0(definition_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.wasmavatar_setDefinition(this.__wbg_ptr, ptr0, len0);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * @param {number | null} [depth]
     */
    setDepth(depth) {
        const ret = wasm.wasmavatar_setDepth(this.__wbg_ptr, !isLikeNone(depth), isLikeNone(depth) ? 0 : depth);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * `full` (default) or `simple`: whether a v2 definition's features and mouth are drawn.
     * @param {string | null} [detail]
     */
    setDetail(detail) {
        var ptr0 = isLikeNone(detail) ? 0 : passStringToWasm0(detail, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        var len0 = WASM_VECTOR_LEN;
        wasm.wasmavatar_setDetail(this.__wbg_ptr, ptr0, len0);
    }
    /**
     * @param {string | null} [eye_color]
     */
    setEyeColor(eye_color) {
        var ptr0 = isLikeNone(eye_color) ? 0 : passStringToWasm0(eye_color, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        var len0 = WASM_VECTOR_LEN;
        wasm.wasmavatar_setEyeColor(this.__wbg_ptr, ptr0, len0);
    }
    /**
     * @param {string} material
     */
    setMaterial(material) {
        const ptr0 = passStringToWasm0(material, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        wasm.wasmavatar_setMaterial(this.__wbg_ptr, ptr0, len0);
    }
    /**
     * @param {string | null} [mood]
     */
    setMood(mood) {
        var ptr0 = isLikeNone(mood) ? 0 : passStringToWasm0(mood, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        var len0 = WASM_VECTOR_LEN;
        wasm.wasmavatar_setMood(this.__wbg_ptr, ptr0, len0);
    }
    /**
     * @param {boolean} reduced
     */
    setReducedMotion(reduced) {
        wasm.wasmavatar_setReducedMotion(this.__wbg_ptr, reduced);
    }
    /**
     * @param {string | null} [state]
     */
    setState(state) {
        var ptr0 = isLikeNone(state) ? 0 : passStringToWasm0(state, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        var len0 = WASM_VECTOR_LEN;
        wasm.wasmavatar_setState(this.__wbg_ptr, ptr0, len0);
    }
    /**
     * @param {boolean} has_view
     * @param {number} yaw
     * @param {number} pitch
     */
    setView(has_view, yaw, pitch) {
        wasm.wasmavatar_setView(this.__wbg_ptr, has_view, yaw, pitch);
    }
    /**
     * Stable cache key for the current avatar shape + depth.
     * @returns {string}
     */
    shapeKey() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.wasmavatar_shapeKey(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * Zero-JSON, zero-copy hot path: step animator in Rust and paint directly onto browser Canvas2D!
     * @param {WasmAvatarRenderer} renderer
     * @param {HTMLCanvasElement} canvas
     * @param {number} now_ms
     * @param {number} time_s
     * @param {boolean} has_target
     * @param {number} target_x
     * @param {number} target_y
     * @param {boolean} hold
     * @param {number} pixels
     * @param {number | null} [bleed]
     */
    stepAndPaintFlat(renderer, canvas, now_ms, time_s, has_target, target_x, target_y, hold, pixels, bleed) {
        _assertClass(renderer, WasmAvatarRenderer);
        const ret = wasm.wasmavatar_stepAndPaintFlat(this.__wbg_ptr, renderer.__wbg_ptr, canvas, now_ms, time_s, has_target, target_x, target_y, hold, pixels, !isLikeNone(bleed), isLikeNone(bleed) ? 0 : bleed);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * @param {WasmAvatarRenderer} renderer
     * @param {HTMLCanvasElement} canvas
     * @param {number} now_ms
     * @param {number} time_s
     * @param {boolean} has_target
     * @param {number} target_x
     * @param {number} target_y
     * @param {boolean} hold
     * @param {number} pixels
     * @param {number | null} [bleed]
     */
    stepAndPaintGpu(renderer, canvas, now_ms, time_s, has_target, target_x, target_y, hold, pixels, bleed) {
        _assertClass(renderer, WasmAvatarRenderer);
        const ret = wasm.wasmavatar_stepAndPaintGpu(this.__wbg_ptr, renderer.__wbg_ptr, canvas, now_ms, time_s, has_target, target_x, target_y, hold, pixels, !isLikeNone(bleed), isLikeNone(bleed) ? 0 : bleed);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * @param {number} now_ms
     * @param {number} time_s
     * @param {boolean} has_target
     * @param {number} target_x
     * @param {number} target_y
     * @param {boolean} hold
     * @param {number} pixels
     * @returns {number}
     */
    stepFrameCount(now_ms, time_s, has_target, target_x, target_y, hold, pixels) {
        const ret = wasm.wasmavatar_stepFrameCount(this.__wbg_ptr, now_ms, time_s, has_target, target_x, target_y, hold, pixels);
        return ret >>> 0;
    }
    /**
     * Step the animator and return all per-frame data needed by the thin WebGL2 fluffy/glass renderer.
     * @param {number} now_ms
     * @param {number} time_s
     * @param {boolean} has_target
     * @param {number} target_x
     * @param {number} target_y
     * @param {boolean} hold
     * @param {number} pixels
     * @returns {string}
     */
    stepMaterialFrameJson(now_ms, time_s, has_target, target_x, target_y, hold, pixels) {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.wasmavatar_stepMaterialFrameJson(this.__wbg_ptr, now_ms, time_s, has_target, target_x, target_y, hold, pixels);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
}
if (Symbol.dispose) WasmAvatar.prototype[Symbol.dispose] = WasmAvatar.prototype.free;

/**
 * Shared browser Canvas2D Path2D cache (replaces tiny-skia on the web with zero pixel copies).
 */
export class WasmAvatarRenderer {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmAvatarRendererFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmavatarrenderer_free(ptr, 0);
    }
    initGpu() {
        const ret = wasm.wasmavatarrenderer_initGpu(this.__wbg_ptr);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    constructor() {
        const ret = wasm.wasmavatarrenderer_new();
        this.__wbg_ptr = ret;
        WasmAvatarRendererFinalization.register(this, this.__wbg_ptr, this);
        return this;
    }
}
if (Symbol.dispose) WasmAvatarRenderer.prototype[Symbol.dispose] = WasmAvatarRenderer.prototype.free;

/**
 * @param {string} definition_json
 * @param {string | null} [options_json]
 * @returns {string}
 */
export function avatarFrameJson(definition_json, options_json) {
    let deferred4_0;
    let deferred4_1;
    try {
        let ptr0, len0, ptr1, len1;
        try {
            ptr0 = passStringToWasm0(definition_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            len0 = WASM_VECTOR_LEN;
            ptr1 = isLikeNone(options_json) ? 0 : passStringToWasm0(options_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            len1 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
            if (ptr0) { wasm.__wbindgen_free(ptr0, len0 * 1, 1); }
            throw e;
        }
        const ret = wasm.avatarFrameJson(ptr0, len0, ptr1, len1);
        var ptr3 = ret[0];
        var len3 = ret[1];
        if (ret[3]) {
            ptr3 = 0; len3 = 0;
            throw takeFromExternrefTable0(ret[2]);
        }
        deferred4_0 = ptr3;
        deferred4_1 = len3;
        return getStringFromWasm0(ptr3, len3);
    } finally {
        wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
    }
}

/**
 * The static silhouette of a built-in avatar's id or a definition's JSON:
 * `{"outline": "M…Z", "eyes": [{"x", "y", "width", "height"}, …]}`.
 * @param {string} shape
 * @returns {string}
 */
export function avatarSilhouetteJson(shape) {
    let deferred3_0;
    let deferred3_1;
    try {
        const ptr0 = passStringToWasm0(shape, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.avatarSilhouetteJson(ptr0, len0);
        var ptr2 = ret[0];
        var len2 = ret[1];
        if (ret[3]) {
            ptr2 = 0; len2 = 0;
            throw takeFromExternrefTable0(ret[2]);
        }
        deferred3_0 = ptr2;
        deferred3_1 = len2;
        return getStringFromWasm0(ptr2, len2);
    } finally {
        wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
    }
}

/**
 * The mesh of an upright capsule around the origin: a state mark's dot or bar.
 * @param {number} radius
 * @param {number} half_height
 * @param {number} cell
 * @returns {FluffyMeshData}
 */
export function buildCapsuleMesh(radius, half_height, cell) {
    const ret = wasm.buildCapsuleMesh(radius, half_height, cell);
    return FluffyMeshData.__wrap(ret);
}

/**
 * @param {string} d
 * @param {number} bx
 * @param {number} by
 * @param {number} bw
 * @param {number} bh
 * @returns {MarkVolumeData | undefined}
 */
export function buildMarkVolume(d, bx, by, bw, bh) {
    const val2 = +bx;
    const val3 = +by;
    const val4 = +bw;
    const val5 = +bh;
    const ptr0 = passStringToWasm0(d, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.buildMarkVolume(ptr0, len0, val2, val3, val4, val5);
    return ret === 0 ? undefined : MarkVolumeData.__wrap(ret);
}

/**
 * Compute the 96x1 RGBA OKLCH dye ramp for a hex color (used by WebGL2 fluffy shader).
 * @param {string} color_hex
 * @returns {Uint8Array}
 */
export function dyeRampRgba(color_hex) {
    const ptr0 = passStringToWasm0(color_hex, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.dyeRampRgba(ptr0, len0);
    var v2 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
    return v2;
}

/**
 * @returns {string}
 */
export function examplesJson() {
    let deferred1_0;
    let deferred1_1;
    try {
        const ret = wasm.examplesJson();
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
    } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
    }
}

/**
 * @param {string} id
 * @returns {string | undefined}
 */
export function getExampleJson(id) {
    const ptr0 = passStringToWasm0(id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.getExampleJson(ptr0, len0);
    let v2;
    if (ret[0] !== 0) {
        v2 = getStringFromWasm0(ret[0], ret[1]);
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
    }
    return v2;
}

/**
 * Built-in material names as a JSON array, in display order.
 * @returns {string}
 */
export function materialIdsJson() {
    let deferred1_0;
    let deferred1_1;
    try {
        const ret = wasm.materialIdsJson();
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
    } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
    }
}

/**
 * @param {number} px
 * @param {number} py
 * @param {number} left
 * @param {number} top
 * @param {number} width
 * @param {number} height
 * @param {number} origin_x
 * @param {number} origin_y
 * @returns {Float64Array}
 */
export function pointerGaze(px, py, left, top, width, height, origin_x, origin_y) {
    const ret = wasm.pointerGaze(px, py, left, top, width, height, origin_x, origin_y);
    var v1 = getArrayF64FromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 8, 8);
    return v1;
}

/**
 * @param {string} definition_json
 * @param {number | null} [depth]
 * @returns {string}
 */
export function renderAvatarScene(definition_json, depth) {
    let deferred4_0;
    let deferred4_1;
    try {
        const val2 = +(isLikeNone(depth) ? 0 : depth);
        const ptr0 = passStringToWasm0(definition_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.renderAvatarScene(ptr0, len0, !isLikeNone(depth), val2);
        var ptr3 = ret[0];
        var len3 = ret[1];
        if (ret[3]) {
            ptr3 = 0; len3 = 0;
            throw takeFromExternrefTable0(ret[2]);
        }
        deferred4_0 = ptr3;
        deferred4_1 = len3;
        return getStringFromWasm0(ptr3, len3);
    } finally {
        wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
    }
}

/**
 * @param {string} definition_json
 * @param {string | null} [options_json]
 * @returns {string}
 */
export function renderAvatarSvg(definition_json, options_json) {
    let deferred4_0;
    let deferred4_1;
    try {
        let ptr0, len0, ptr1, len1;
        try {
            ptr0 = passStringToWasm0(definition_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            len0 = WASM_VECTOR_LEN;
            ptr1 = isLikeNone(options_json) ? 0 : passStringToWasm0(options_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            len1 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
            if (ptr0) { wasm.__wbindgen_free(ptr0, len0 * 1, 1); }
            throw e;
        }
        const ret = wasm.renderAvatarSvg(ptr0, len0, ptr1, len1);
        var ptr3 = ret[0];
        var len3 = ret[1];
        if (ret[3]) {
            ptr3 = 0; len3 = 0;
            throw takeFromExternrefTable0(ret[2]);
        }
        deferred4_0 = ptr3;
        deferred4_1 = len3;
        return getStringFromWasm0(ptr3, len3);
    } finally {
        wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
    }
}

/**
 * @param {string} definition_json
 * @param {string | null} [options_json]
 * @returns {string}
 */
export function sceneFrameJson(definition_json, options_json) {
    let deferred4_0;
    let deferred4_1;
    try {
        let ptr0, len0, ptr1, len1;
        try {
            ptr0 = passStringToWasm0(definition_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            len0 = WASM_VECTOR_LEN;
            ptr1 = isLikeNone(options_json) ? 0 : passStringToWasm0(options_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            len1 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
            if (ptr0) { wasm.__wbindgen_free(ptr0, len0 * 1, 1); }
            throw e;
        }
        const ret = wasm.sceneFrameJson(ptr0, len0, ptr1, len1);
        var ptr3 = ret[0];
        var len3 = ret[1];
        if (ret[3]) {
            ptr3 = 0; len3 = 0;
            throw takeFromExternrefTable0(ret[2]);
        }
        deferred4_0 = ptr3;
        deferred4_1 = len3;
        return getStringFromWasm0(ptr3, len3);
    } finally {
        wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
    }
}

/**
 * @param {string} json
 * @returns {string}
 */
export function validateAvatarJson(json) {
    let deferred2_0;
    let deferred2_1;
    try {
        const ptr0 = passStringToWasm0(json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.validateAvatarJson(ptr0, len0);
        deferred2_0 = ret[0];
        deferred2_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
    } finally {
        wasm.__wbindgen_free(deferred2_0, deferred2_1, 1);
    }
}

/**
 * @returns {number}
 */
export function wasmMemoryBytes() {
    const ret = wasm.wasmMemoryBytes();
    return ret >>> 0;
}
function __wbg_get_imports() {
    const import0 = {
        __proto__: null,
        __wbg___wbindgen_memory_17a1178bc3328ea3: function() {
            const ret = wasm.memory;
            return ret;
        },
        __wbg___wbindgen_throw_4c88d8bf264fd984: function(arg0, arg1) {
            throw new Error(getStringFromWasm0(arg0, arg1));
        },
        __wbg_addColorStop_5062bdb863ddbc7c: function() { return handleError(function (arg0, arg1, arg2, arg3) {
            arg0.addColorStop(arg1, getStringFromWasm0(arg2, arg3));
        }, arguments); },
        __wbg_arcTo_a347b807c468785d: function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5) {
            arg0.arcTo(arg1, arg2, arg3, arg4, arg5);
        }, arguments); },
        __wbg_beginPath_ab690dc0c7efe6dc: function(arg0) {
            arg0.beginPath();
        },
        __wbg_buffer_0eaa216bac6b8749: function(arg0) {
            const ret = arg0.buffer;
            return ret;
        },
        __wbg_byteLength_fa48f24814f5ef46: function(arg0) {
            const ret = arg0.byteLength;
            return ret;
        },
        __wbg_clearRect_428f96a6ba73b2f4: function(arg0, arg1, arg2, arg3, arg4) {
            arg0.clearRect(arg1, arg2, arg3, arg4);
        },
        __wbg_closePath_e9e11e034c5d75a3: function(arg0) {
            arg0.closePath();
        },
        __wbg_createLinearGradient_d1048a4a2378e666: function(arg0, arg1, arg2, arg3, arg4) {
            const ret = arg0.createLinearGradient(arg1, arg2, arg3, arg4);
            return ret;
        },
        __wbg_fill_0f2da6eee5a2e8d4: function(arg0, arg1) {
            arg0.fill(arg1);
        },
        __wbg_fill_b14f092795a41aba: function(arg0, arg1, arg2) {
            arg0.fill(arg1, __wbindgen_enum_CanvasWindingRule[arg2]);
        },
        __wbg_fill_cb36fe21a8d46cd7: function(arg0) {
            arg0.fill();
        },
        __wbg_getContext_d93f904b714852ae: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = arg0.getContext(getStringFromWasm0(arg1, arg2));
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        }, arguments); },
        __wbg_height_ac6f1c3f49c13fe2: function(arg0) {
            const ret = arg0.height;
            return ret;
        },
        __wbg_instanceof_CanvasRenderingContext2d_72a60be8aaadecab: function(arg0) {
            let result;
            try {
                result = arg0 instanceof CanvasRenderingContext2D;
            } catch (_) {
                result = false;
            }
            const ret = result;
            return ret;
        },
        __wbg_lineTo_91262b25fb37c461: function(arg0, arg1, arg2) {
            arg0.lineTo(arg1, arg2);
        },
        __wbg_moveTo_b4cd3b0b7e1585a5: function(arg0, arg1, arg2) {
            arg0.moveTo(arg1, arg2);
        },
        __wbg_new_with_path_string_7a9f5ad85cc85cb7: function() { return handleError(function (arg0, arg1) {
            const ret = new Path2D(getStringFromWasm0(arg0, arg1));
            return ret;
        }, arguments); },
        __wbg_setTransform_ee8f5d076fcdec0f: function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6) {
            arg0.setTransform(arg1, arg2, arg3, arg4, arg5, arg6);
        }, arguments); },
        __wbg_set_fillStyle_94e9d6bece177fdd: function(arg0, arg1) {
            arg0.fillStyle = arg1;
        },
        __wbg_set_fillStyle_95fde67582a9c695: function(arg0, arg1, arg2) {
            arg0.fillStyle = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_height_ae0610d318c3428c: function(arg0, arg1) {
            arg0.height = arg1 >>> 0;
        },
        __wbg_set_lineCap_e73c68b48b40a360: function(arg0, arg1, arg2) {
            arg0.lineCap = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_lineWidth_12f039d09cd36dad: function(arg0, arg1) {
            arg0.lineWidth = arg1;
        },
        __wbg_set_strokeStyle_b90c8a6e0d37c80d: function(arg0, arg1, arg2) {
            arg0.strokeStyle = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_width_5f89a551b5472887: function(arg0, arg1) {
            arg0.width = arg1 >>> 0;
        },
        __wbg_stroke_d0000fc205da5c3e: function(arg0, arg1) {
            arg0.stroke(arg1);
        },
        __wbg_width_babc5dc7654771b1: function(arg0) {
            const ret = arg0.width;
            return ret;
        },
        __wbindgen_generic_0000000000000001: function(arg0, arg1) {
            // Cast intrinsic for `Ref(String) -> Externref`.
            const ret = getStringFromWasm0(arg0, arg1);
            return ret;
        },
        __wbindgen_init_externref_table: function() {
            const table = wasm.__wbindgen_externrefs;
            table.set(0, undefined);
            table.set(1024, undefined);
            table.set(1025, null);
            table.set(1026, true);
            table.set(1027, false);
        },
    };
    return {
        __proto__: null,
        "./bot_mascot_wasm_bg.js": import0,
    };
}

const __wbindgen_enum_CanvasWindingRule = ["nonzero", "evenodd"];
const FluffyMeshDataFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_fluffymeshdata_free(ptr, 1));
const GlassSdfDataFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_glasssdfdata_free(ptr, 1));
const MarkVolumeDataFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_markvolumedata_free(ptr, 1));
const WasmAvatarFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmavatar_free(ptr, 1));
const WasmAvatarRendererFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmavatarrenderer_free(ptr, 1));

function addToExternrefTable0(obj) {
    const idx = wasm.__externref_table_alloc();
    wasm.__wbindgen_externrefs.set(idx, obj);
    return idx;
}

function _assertClass(instance, klass) {
    if (!(instance instanceof klass)) {
        throw new Error(`expected instance of ${klass.name}`);
    }
}

function getArrayF32FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getFloat32ArrayMemory0().subarray(ptr / 4, ptr / 4 + len);
}

function getArrayF64FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getFloat64ArrayMemory0().subarray(ptr / 8, ptr / 8 + len);
}

function getArrayU16FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getUint16ArrayMemory0().subarray(ptr / 2, ptr / 2 + len);
}

function getArrayU32FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getUint32ArrayMemory0().subarray(ptr / 4, ptr / 4 + len);
}

function getArrayU8FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getUint8ArrayMemory0().subarray(ptr / 1, ptr / 1 + len);
}

let cachedFloat32ArrayMemory0 = null;
function getFloat32ArrayMemory0() {
    if (cachedFloat32ArrayMemory0 === null || cachedFloat32ArrayMemory0.byteLength === 0) {
        cachedFloat32ArrayMemory0 = new Float32Array(wasm.memory.buffer);
    }
    return cachedFloat32ArrayMemory0;
}

let cachedFloat64ArrayMemory0 = null;
function getFloat64ArrayMemory0() {
    if (cachedFloat64ArrayMemory0 === null || cachedFloat64ArrayMemory0.byteLength === 0) {
        cachedFloat64ArrayMemory0 = new Float64Array(wasm.memory.buffer);
    }
    return cachedFloat64ArrayMemory0;
}

function getStringFromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return decodeText(getUint8ArrayMemory0().subarray(ptr, ptr + len));
}

let cachedUint16ArrayMemory0 = null;
function getUint16ArrayMemory0() {
    if (cachedUint16ArrayMemory0 === null || cachedUint16ArrayMemory0.byteLength === 0) {
        cachedUint16ArrayMemory0 = new Uint16Array(wasm.memory.buffer);
    }
    return cachedUint16ArrayMemory0;
}

let cachedUint32ArrayMemory0 = null;
function getUint32ArrayMemory0() {
    if (cachedUint32ArrayMemory0 === null || cachedUint32ArrayMemory0.byteLength === 0) {
        cachedUint32ArrayMemory0 = new Uint32Array(wasm.memory.buffer);
    }
    return cachedUint32ArrayMemory0;
}

let cachedUint8ArrayMemory0 = null;
function getUint8ArrayMemory0() {
    if (cachedUint8ArrayMemory0 === null || cachedUint8ArrayMemory0.byteLength === 0) {
        cachedUint8ArrayMemory0 = new Uint8Array(wasm.memory.buffer);
    }
    return cachedUint8ArrayMemory0;
}

function handleError(f, args) {
    try {
        return f.apply(this, args);
    } catch (e) {
        const idx = addToExternrefTable0(e);
        wasm.__wbindgen_exn_store(idx);
    }
}

function isLikeNone(x) {
    return x === undefined || x === null;
}

function passStringToWasm0(arg, malloc, realloc) {
    if (realloc === undefined) {
        const buf = cachedTextEncoder.encode(arg);
        const ptr = malloc(buf.length, 1) >>> 0;
        getUint8ArrayMemory0().subarray(ptr, ptr + buf.length).set(buf);
        WASM_VECTOR_LEN = buf.length;
        return ptr;
    }

    let len = arg.length;
    let ptr = malloc(len, 1) >>> 0;

    const mem = getUint8ArrayMemory0();

    let offset = 0;

    for (; offset < len; offset++) {
        const code = arg.charCodeAt(offset);
        if (code > 0x7F) break;
        mem[ptr + offset] = code;
    }
    if (offset !== len) {
        if (offset !== 0) {
            arg = arg.slice(offset);
        }
        ptr = realloc(ptr, len, len = offset + arg.length * 3, 1) >>> 0;
        const view = getUint8ArrayMemory0().subarray(ptr + offset, ptr + len);
        const ret = cachedTextEncoder.encodeInto(arg, view);

        offset += ret.written;
        ptr = realloc(ptr, len, offset, 1) >>> 0;
    }

    WASM_VECTOR_LEN = offset;
    return ptr;
}

function takeFromExternrefTable0(idx) {
    const value = wasm.__wbindgen_externrefs.get(idx);
    wasm.__externref_table_dealloc(idx);
    return value;
}

let cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true });
cachedTextDecoder.decode();
const MAX_SAFARI_DECODE_BYTES = 2146435072;
let numBytesDecoded = 0;
function decodeText(bytes) {
    numBytesDecoded += bytes.length;
    if (numBytesDecoded >= MAX_SAFARI_DECODE_BYTES) {
        cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true });
        cachedTextDecoder.decode();
        numBytesDecoded = bytes.length;
    }
    return cachedTextDecoder.decode(bytes);
}

const cachedTextEncoder = new TextEncoder();

if (!('encodeInto' in cachedTextEncoder)) {
    cachedTextEncoder.encodeInto = function (arg, view) {
        const buf = cachedTextEncoder.encode(arg);
        view.set(buf);
        return {
            read: arg.length,
            written: buf.length
        };
    };
}

let WASM_VECTOR_LEN = 0;

let wasmModule, wasmInstance, wasm;
function __wbg_finalize_init(instance, module) {
    wasmInstance = instance;
    wasm = instance.exports;
    wasmModule = module;
    cachedFloat32ArrayMemory0 = null;
    cachedFloat64ArrayMemory0 = null;
    cachedUint16ArrayMemory0 = null;
    cachedUint32ArrayMemory0 = null;
    cachedUint8ArrayMemory0 = null;
    wasm.__wbindgen_start();
    return wasm;
}

async function __wbg_load(module, imports) {
    if (typeof Response === 'function' && module instanceof Response) {
        if (!module.ok) {
            throw new Error(`failed to fetch Wasm: ${module.status} ${module.statusText} fetching '${module.url}'`);
        }

        if (typeof WebAssembly.instantiateStreaming === 'function') {
            try {
                return await WebAssembly.instantiateStreaming(module, imports);
            } catch (e) {
                const validResponse = expectedResponseType(module.type);

                if (validResponse && module.headers.get('Content-Type') !== 'application/wasm') {
                    console.warn("`WebAssembly.instantiateStreaming` failed because your server does not serve Wasm with `application/wasm` MIME type. Falling back to `WebAssembly.instantiate` which is slower. Original error:\n", e);

                } else { throw e; }
            }
        }

        const bytes = await module.arrayBuffer();
        return await WebAssembly.instantiate(bytes, imports);
    } else {
        const instance = await WebAssembly.instantiate(module, imports);

        if (instance instanceof WebAssembly.Instance) {
            return { instance, module };
        } else {
            return instance;
        }
    }

    function expectedResponseType(type) {
        switch (type) {
            case 'basic': case 'cors': case 'default': return true;
        }
        return false;
    }
}

function initSync(module) {
    if (wasm !== undefined) return wasm;


    if (module !== undefined) {
        if (Object.getPrototypeOf(module) === Object.prototype) {
            ({module} = module)
        } else {
            console.warn('using deprecated parameters for `initSync()`; pass a single object instead')
        }
    }

    const imports = __wbg_get_imports();
    if (!(module instanceof WebAssembly.Module)) {
        module = new WebAssembly.Module(module);
    }
    const instance = new WebAssembly.Instance(module, imports);
    return __wbg_finalize_init(instance, module);
}

let __wbg_init_promise;
async function __wbg_init(module_or_path) {
    if (wasm !== undefined) return wasm;
    if (__wbg_init_promise === undefined) {
        __wbg_init_promise = __wbg_init_once(module_or_path);
        __wbg_init_promise.catch(() => { __wbg_init_promise = undefined; });
    }
    return __wbg_init_promise;
}

async function __wbg_init_once(module_or_path) {

    if (module_or_path !== undefined) {
        if (Object.getPrototypeOf(module_or_path) === Object.prototype) {
            ({module_or_path} = module_or_path)
        } else {
            console.warn('using deprecated parameters for the initialization function; pass a single object instead')
        }
    }

    if (module_or_path === undefined) {
        module_or_path = new URL('bot_mascot_wasm_bg.wasm', import.meta.url);
    }
    const imports = __wbg_get_imports();

    if (typeof module_or_path === 'string' || (typeof Request === 'function' && module_or_path instanceof Request) || (typeof URL === 'function' && module_or_path instanceof URL)) {
        module_or_path = fetch(module_or_path);
    }

    const { instance, module } = await __wbg_load(await module_or_path, imports);

    return __wbg_finalize_init(instance, module);
}

export { initSync, __wbg_init as default };
