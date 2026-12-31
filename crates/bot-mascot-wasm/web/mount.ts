/**
 * Drop-in `mountAvatar` TypeScript wrapper backed by `bot-mascot-wasm`.
 * Uses Canvas2D for `flat`, and a shared WebGL2 shader driver for the other materials.
 */
import {
  SharedWebGLRenderer,
  paintMaterialFrame,
  type FluffyMeshDataHandle,
  type GlassSdfDataHandle,
  type MarkVolumeDataHandle,
  type MaterialFramePayload,
} from './webgl';

export type AvatarState =
  | 'idle'
  | 'listening'
  | 'thinking'
  | 'working'
  | 'speaking'
  | 'waiting'
  | 'question'
  | 'blocked'
  | 'error'
  | 'sleeping'
  | 'done';
export type AvatarMood = 'neutral' | 'happy' | 'excited' | 'curious' | 'surprised';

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
  body: { path: string };
  eyes: { x: number; y: number; spacing: number; scale: number };
  /** Named hex colors; `body` is the avatar's own color, used when no `color` option is given. */
  palette?: Record<string, string>;
  features?: AvatarFeature[];
  mouth?: { x: number; y: number; width: number };
}

/** `simple` draws the body and eyes alone. */
export type AvatarDetail = 'full' | 'simple';

export interface MaterialToken {
  readonly id: 'fluffy' | 'glass' | 'metal';
}

export const fluffy: MaterialToken = Object.freeze({ id: 'fluffy' });
export const glass: MaterialToken = Object.freeze({ id: 'glass' });
export const metal: MaterialToken = Object.freeze({ id: 'metal' });
export type AvatarMaterial = 'flat' | MaterialToken;

export interface AvatarOptions {
  definition: AvatarDefinition;
  color?: string;
  eyeColor?: string;
  state?: AvatarState;
  mood?: AvatarMood;
  followPointer?: boolean;
  /** React to clicks (poke) and pointer rubbing (petting). Defaults to `true`. */
  interactive?: boolean;
  lookAt?: { x: number; y: number } | null;
  holdGaze?: boolean;
  view?: { yaw: number; pitch: number };
  depth?: number;
  reducedMotion?: boolean | 'system';
  material?: AvatarMaterial;
  still?: boolean;
  detail?: AvatarDetail;
  label?: string;
}

export interface MountedAvatar {
  update(partial: Partial<AvatarOptions>): void;
  /** Trigger a playful click/poke reaction. */
  poke(): void;
  /** Feed petting energy (`0..1`, default `0.7`). */
  pet(strength?: number): void;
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
  poke(nowMs: number): void;
  pet(nowMs: number, strength: number): void;
  cancelReaction(): void;
  renderSvg(timeS: number): string;
  stepAndPaintFlat(
    renderer: unknown,
    canvas: HTMLCanvasElement,
    nowMs: number,
    timeS: number,
    hasTarget: boolean,
    targetX: number,
    targetY: number,
    hold: boolean,
    pixels: number,
    bleed?: number,
  ): void;
  buildFluffyMesh(cell: number): FluffyMeshDataHandle;
  bakeGlassSdf(hiRes: boolean): GlassSdfDataHandle;
  bakeMetalSdf(hiRes: boolean): GlassSdfDataHandle;
  paintLayersJson(): string;
  stepMaterialFrameJson(
    nowMs: number,
    timeS: number,
    hasTarget: boolean,
    targetX: number,
    targetY: number,
    hold: boolean,
    pixels: number,
  ): string;
  stepAndPaintGpu(
    renderer: unknown,
    canvas: HTMLCanvasElement,
    nowMs: number,
    timeS: number,
    hasTarget: boolean,
    targetX: number,
    targetY: number,
    hold: boolean,
    pixels: number,
    bleed?: number,
  ): void | Promise<void>;
  free(): void;
}

export interface WasmBindings {
  buildCapsuleMesh(radius: number, halfHeight: number, cell: number): FluffyMeshDataHandle;
  buildMarkVolume?(d: string, bx: number, by: number, bw: number, bh: number): MarkVolumeDataHandle | undefined;
  avatarSilhouetteJson(shape: string): string;
  dyeRampRgba(colorHex: string): Uint8Array;
  pointerGaze(
    px: number,
    py: number,
    left: number,
    top: number,
    width: number,
    height: number,
    originX: number,
    originY: number,
  ): Float64Array | number[];
  WasmAvatar: new (definitionJson: string, depth?: number) => WasmAvatarHandle;
  WasmAvatarRenderer: new () => {
    initGpu(): void | Promise<void>;
    free(): void;
  };
}

let sharedRenderer: InstanceType<WasmBindings['WasmAvatarRenderer']> | null = null;
let sharedWebGL: SharedWebGLRenderer | null | undefined = undefined;

function getWebGLRenderer(): SharedWebGLRenderer | null {
  if (sharedWebGL === undefined) {
    sharedWebGL = SharedWebGLRenderer.tryCreate();
  }
  return sharedWebGL;
}

function materialNameOf(m: AvatarMaterial | undefined): 'flat' | MaterialToken['id'] {
  if (!m || m === 'flat') return 'flat';
  return m.id;
}

function resolveReduced(setting: boolean | 'system' | undefined): boolean {
  if (typeof setting === 'boolean') return setting;
  return typeof window !== 'undefined' && window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
}

export interface AvatarSilhouette {
  /** Closed, non-overlapping subpaths as SVG path data: absolute M, L, Q, C and Z only. */
  outline: string;
  /** The left and right eye: open, neutral, and as the definition sizes them. */
  eyes: { x: number; y: number; width: number; height: number }[];
}

/**
 * The static silhouette of a built-in avatar (by id) or a definition, in the 0 0 100 100 viewBox:
 * its body merged into one outline, and its resting eyes. Needs no DOM or canvas.
 * Throws an `Error` for an unknown id or an invalid definition.
 */
export function avatarSilhouette(
  wasm: Pick<WasmBindings, 'avatarSilhouetteJson'>,
  shape: string | AvatarDefinition,
): AvatarSilhouette {
  try {
    return JSON.parse(wasm.avatarSilhouetteJson(typeof shape === 'string' ? shape : JSON.stringify(shape)));
  } catch (e) {
    throw e instanceof Error ? e : new Error(String(e));
  }
}

/**
 * Transparent viewBox overscan (in 0..100 viewBox units) on each side of the canvas so orbiting
 * ribbons, bounce, marks, and fluffy pile bleed naturally outside the layout box just like
 * `<svg viewBox="0 0 100 100" overflow="visible">`.
 */
const CANVAS_BLEED = 40;
const CANVAS_SPAN = 100 + 2 * CANVAS_BLEED;

/**
 * Mount a live or still avatar into `element` using the zero-JSON Rust/WASM renderer.
 */
export function mountAvatar(
  wasm: WasmBindings,
  element: HTMLElement,
  initial: AvatarOptions,
): MountedAvatar {
  let opts: AvatarOptions = { ...initial };
  let destroyed = false;
  let rafId = 0;
  let pointer: { x: number; y: number } | null = null;
  let lastDef = opts.definition;
  const startedAt = performance.now();

  sharedRenderer ??= new wasm.WasmAvatarRenderer();
  const handle = new wasm.WasmAvatar(JSON.stringify(opts.definition), opts.depth);

  const syncOptions = (forceDef = false) => {
    if (forceDef || opts.definition !== lastDef) {
      handle.setDefinition(JSON.stringify(opts.definition));
      lastDef = opts.definition;
    }
    handle.setDepth(opts.depth);
    handle.setColor(opts.color);
    handle.setEyeColor(opts.eyeColor);
    handle.setState(opts.state);
    handle.setMood(opts.mood);
    handle.setView(opts.view !== undefined, opts.view?.yaw ?? 0, opts.view?.pitch ?? 0);
    handle.setReducedMotion(resolveReduced(opts.reducedMotion));
    handle.setMaterial(materialNameOf(opts.material));
    if (opts.interactive === false) {
      handle.cancelReaction();
    }
    handle.setDetail(opts.detail);
  };
  syncOptions(false);

  let setRelative = false;
  if (typeof window !== 'undefined' && window.getComputedStyle(element).position === 'static') {
    element.style.position = 'relative';
    setRelative = true;
  }

  const canvas = document.createElement('canvas');
  canvas.style.cssText = `position:absolute;inset:-${CANVAS_BLEED}%;width:${CANVAS_SPAN}%;height:${CANVAS_SPAN}%;display:block;pointer-events:none`;
  element.replaceChildren(canvas);

  const applyAria = () => {
    const label = opts.label ?? opts.definition.name;
    if (label === '') {
      element.setAttribute('aria-hidden', 'true');
      element.removeAttribute('role');
      element.removeAttribute('aria-label');
    } else {
      element.removeAttribute('aria-hidden');
      element.setAttribute('role', 'img');
      element.setAttribute('aria-label', label);
    }
  };
  applyAria();

  const onPointerMove = (e: PointerEvent) => {
    pointer = { x: e.clientX, y: e.clientY };
  };
  const onPointerLeave = () => {
    pointer = null;
  };
  window.addEventListener('pointermove', onPointerMove, { passive: true });
  window.addEventListener('pointerleave', onPointerLeave, { passive: true });

  // Interactive click (poke) and deliberate back-and-forth rub (pet) gestures.
  let pressDown: { id: number; x: number; y: number; at: number } | null = null;
  let lastRub: { x: number; y: number; dx: number; at: number } | null = null;
  let rubDistance = 0;
  let rubReversals = 0;

  const resetRub = () => {
    lastRub = null;
    rubDistance = 0;
    rubReversals = 0;
  };

  const onElPointerDown = (e: PointerEvent) => {
    resetRub();
    if (opts.interactive === false || opts.still || e.button !== 0) return;
    pressDown = { id: e.pointerId, x: e.clientX, y: e.clientY, at: performance.now() };
  };
  const onElPointerUp = (e: PointerEvent) => {
    if (!pressDown || pressDown.id !== e.pointerId) return;
    const d = pressDown;
    pressDown = null;
    if (opts.interactive === false || opts.still) return;
    const dist = Math.hypot(e.clientX - d.x, e.clientY - d.y);
    if (dist < 6 && performance.now() - d.at < 350) {
      handle.poke(performance.now());
    }
  };
  const onElPointerCancel = () => {
    pressDown = null;
    resetRub();
  };
  const onElPointerMove = (e: PointerEvent) => {
    if (opts.interactive === false || opts.still || e.buttons !== 0) {
      if (e.buttons !== 0) handle.cancelReaction();
      resetRub();
      return;
    }
    const now = performance.now();
    if (lastRub && now - lastRub.at < 220) {
      const dx = e.clientX - lastRub.x;
      const dy = e.clientY - lastRub.y;
      const step = Math.hypot(dx, dy);
      rubDistance += step;
      if (Math.abs(dx) > 2 && lastRub.dx !== 0 && Math.sign(dx) !== Math.sign(lastRub.dx)) {
        rubReversals += 1;
      }
      // Require deliberate back-and-forth petting rather than a single cursor pass-through.
      if (rubReversals >= 1 && rubDistance > 75) {
        handle.pet(now, Math.min(1, step / 24));
      }
      lastRub = { x: e.clientX, y: e.clientY, dx: Math.abs(dx) > 2 ? dx : lastRub.dx, at: now };
    } else {
      rubDistance = 0;
      rubReversals = 0;
      lastRub = { x: e.clientX, y: e.clientY, dx: 0, at: now };
    }
  };
  const onElPointerLeave = () => {
    resetRub();
  };
  element.addEventListener('pointerdown', onElPointerDown, { passive: true });
  element.addEventListener('pointerup', onElPointerUp, { passive: true });
  element.addEventListener('pointercancel', onElPointerCancel, { passive: true });
  element.addEventListener('pointermove', onElPointerMove, { passive: true });
  element.addEventListener('pointerleave', onElPointerLeave, { passive: true });

  // Observers replace a per-frame getBoundingClientRect (a forced layout) and skip offscreen frames.
  let boxW = 0;
  let boxH = 0;
  let visible = true;
  const resizeObserver =
    typeof ResizeObserver === 'undefined'
      ? null
      : new ResizeObserver((entries) => {
          const box = entries[entries.length - 1].contentRect;
          boxW = box.width;
          boxH = box.height;
        });
  resizeObserver?.observe(element);
  const intersectionObserver =
    typeof IntersectionObserver === 'undefined'
      ? null
      : new IntersectionObserver((entries) => {
          const wasVisible = visible;
          visible = entries[entries.length - 1].isIntersecting;
          if (visible && !wasVisible && !opts.still && !destroyed) {
            cancelAnimationFrame(rafId);
            rafId = requestAnimationFrame(loop);
          }
        });
  intersectionObserver?.observe(element);

  const renderFrame = (now: number) => {
    if (destroyed) return;
    const following = !opts.lookAt && opts.followPointer && pointer !== null;
    let rect: DOMRect | null = null;
    if (following || !resizeObserver || (boxW === 0 && boxH === 0)) {
      rect = element.getBoundingClientRect();
      boxW = rect.width;
      boxH = rect.height;
    }
    const cssSize = Math.max(16, Math.round(Math.min(boxW, boxH) || 96));
    const dpr = window.devicePixelRatio || 1;
    const basePixels = Math.min(1024, Math.max(32, Math.round(cssSize * dpr)));
    const canvasPixels = Math.round((basePixels * CANVAS_SPAN) / 100);
    const mat = materialNameOf(opts.material);
    const timeS = opts.still ? 0 : (now - startedAt) / 1000;

    if (opts.still && mat === 'flat') {
      element.innerHTML = handle.renderSvg(0);
      return;
    }

    let hasTarget = false;
    let tx = 0;
    let ty = 0;
    if (opts.lookAt) {
      hasTarget = true;
      tx = opts.lookAt.x;
      ty = opts.lookAt.y;
    } else if (following && pointer && rect) {
      const g = wasm.pointerGaze(
        pointer.x,
        pointer.y,
        rect.left,
        rect.top,
        rect.width,
        rect.height,
        opts.definition.eyes.x / 100,
        opts.definition.eyes.y / 100,
      );
      hasTarget = true;
      tx = g[0];
      ty = g[1];
    }

    if (mat === 'flat' || opts.depth === 0) {
      if (canvas.parentElement !== element) element.replaceChildren(canvas);
      handle.stepAndPaintFlat(
        sharedRenderer,
        canvas,
        now,
        timeS,
        hasTarget,
        tx,
        ty,
        opts.holdGaze === true,
        canvasPixels,
        CANVAS_BLEED,
      );
    } else {
      if (canvas.parentElement !== element) element.replaceChildren(canvas);
      const glr = getWebGLRenderer();
      if (glr) {
        const frame = JSON.parse(
          handle.stepMaterialFrameJson(
            now,
            timeS,
            hasTarget,
            tx,
            ty,
            opts.holdGaze === true,
            basePixels,
          ),
        ) as MaterialFramePayload;
        paintMaterialFrame(glr, canvas, mat, handle, wasm, frame, canvasPixels, CANVAS_BLEED);
      } else {
        handle.stepAndPaintFlat(
          sharedRenderer,
          canvas,
          now,
          timeS,
          hasTarget,
          tx,
          ty,
          opts.holdGaze === true,
          canvasPixels,
          CANVAS_BLEED,
        );
      }
    }
  };

  const loop = (now: number) => {
    if (destroyed) return;
    if (!visible && !opts.still) return;
    renderFrame(now);
    if (!opts.still) {
      rafId = requestAnimationFrame(loop);
    }
  };

  rafId = requestAnimationFrame(loop);

  return {
    update(partial: Partial<AvatarOptions>) {
      if (destroyed) return;
      const wasStill = opts.still;
      opts = { ...opts, ...partial };
      syncOptions();
      applyAria();
      if (opts.still) {
        cancelAnimationFrame(rafId);
        renderFrame(performance.now());
      } else if (wasStill) {
        cancelAnimationFrame(rafId);
        rafId = requestAnimationFrame(loop);
      }
    },
    poke() {
      if (destroyed || opts.still) return;
      handle.poke(performance.now());
    },
    pet(strength = 0.7) {
      if (destroyed || opts.still) return;
      handle.pet(performance.now(), strength);
    },
    destroy() {
      destroyed = true;
      cancelAnimationFrame(rafId);
      window.removeEventListener('pointermove', onPointerMove);
      window.removeEventListener('pointerleave', onPointerLeave);
      element.removeEventListener('pointerdown', onElPointerDown);
      element.removeEventListener('pointerup', onElPointerUp);
      element.removeEventListener('pointercancel', onElPointerCancel);
      element.removeEventListener('pointermove', onElPointerMove);
      element.removeEventListener('pointerleave', onElPointerLeave);
      resizeObserver?.disconnect();
      intersectionObserver?.disconnect();
      handle.free();
      if (setRelative) element.style.position = '';
      element.replaceChildren();
    },
  };
}
