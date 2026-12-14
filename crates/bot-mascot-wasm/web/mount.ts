/**
 * Drop-in `mountAvatar` TypeScript wrapper backed by `bot-mascot-wasm`.
 * Uses the zero-JSON `WasmAvatar` handle for 60+ FPS live animation.
 */

export type AvatarState = 'idle' | 'thinking' | 'working' | 'waiting' | 'blocked' | 'done';
export type AvatarMood = 'neutral' | 'happy';

export interface AvatarDefinition {
  version: 1;
  id: string;
  name: string;
  body: { path: string };
  eyes: { x: number; y: number; spacing: number; scale: number };
}

export interface MaterialToken {
  readonly id: 'fluffy' | 'glass';
}

export const fluffy: MaterialToken = Object.freeze({ id: 'fluffy' });
export const glass: MaterialToken = Object.freeze({ id: 'glass' });
export type AvatarMaterial = 'flat' | MaterialToken;

export interface AvatarOptions {
  definition: AvatarDefinition;
  color?: string;
  eyeColor?: string;
  state?: AvatarState;
  mood?: AvatarMood;
  followPointer?: boolean;
  lookAt?: { x: number; y: number } | null;
  holdGaze?: boolean;
  view?: { yaw: number; pitch: number };
  depth?: number;
  reducedMotion?: boolean | 'system';
  material?: AvatarMaterial;
  still?: boolean;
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
  ): void;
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
  ): void | Promise<void>;
  free(): void;
}

export interface WasmBindings {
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
let gpuInitPromise: Promise<void> | null = null;

function materialNameOf(m: AvatarMaterial | undefined): 'flat' | 'fluffy' | 'glass' {
  if (!m || m === 'flat') return 'flat';
  return m.id;
}

function resolveReduced(setting: boolean | 'system' | undefined): boolean {
  if (typeof setting === 'boolean') return setting;
  return typeof window !== 'undefined' && window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
}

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
  let inFlight = false;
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
  };
  syncOptions(false);

  const canvas = document.createElement('canvas');
  canvas.style.cssText = 'width:100%;height:100%;display:block';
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

  const renderFrame = (now: number) => {
    if (destroyed) return;
    const rect = element.getBoundingClientRect();
    const cssSize = Math.max(16, Math.round(Math.min(rect.width, rect.height) || 96));
    const dpr = window.devicePixelRatio || 1;
    const pixels = Math.min(1024, Math.max(32, Math.round(cssSize * dpr)));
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
    } else if (opts.followPointer && pointer) {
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

    if (mat === 'flat') {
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
        pixels,
      );
    } else if (!inFlight) {
      if (canvas.parentElement !== element) element.replaceChildren(canvas);
      inFlight = true;
      gpuInitPromise ??= Promise.resolve().then(() => sharedRenderer!.initGpu()).catch(() => {});
      gpuInitPromise
        .then(() =>
          handle.stepAndPaintGpu(
            sharedRenderer,
            canvas,
            now,
            timeS,
            hasTarget,
            tx,
            ty,
            opts.holdGaze === true,
            pixels,
          ),
        )
        .finally(() => {
          inFlight = false;
        });
    }
  };

  const loop = (now: number) => {
    if (destroyed) return;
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
        rafId = requestAnimationFrame(loop);
      }
    },
    destroy() {
      destroyed = true;
      cancelAnimationFrame(rafId);
      window.removeEventListener('pointermove', onPointerMove);
      window.removeEventListener('pointerleave', onPointerLeave);
      handle.free();
      element.replaceChildren();
    },
  };
}
