// web/mount.ts
var fluffy = Object.freeze({ id: "fluffy" });
var glass = Object.freeze({ id: "glass" });
var sharedRenderer = null;
var gpuInitPromise = null;
function materialNameOf(m) {
  if (!m || m === "flat")
    return "flat";
  return m.id;
}
function resolveReduced(setting) {
  if (typeof setting === "boolean")
    return setting;
  return typeof window !== "undefined" && window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
}
function mountAvatar(wasm, element, initial) {
  let opts = { ...initial };
  let destroyed = false;
  let rafId = 0;
  let pointer = null;
  let inFlight = false;
  let lastDef = opts.definition;
  const startedAt = performance.now();
  sharedRenderer ??= new wasm.WasmAvatarRenderer;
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
  const canvas = document.createElement("canvas");
  canvas.style.cssText = "width:100%;height:100%;display:block";
  element.replaceChildren(canvas);
  const applyAria = () => {
    const label = opts.label ?? opts.definition.name;
    if (label === "") {
      element.setAttribute("aria-hidden", "true");
      element.removeAttribute("role");
      element.removeAttribute("aria-label");
    } else {
      element.removeAttribute("aria-hidden");
      element.setAttribute("role", "img");
      element.setAttribute("aria-label", label);
    }
  };
  applyAria();
  const onPointerMove = (e) => {
    pointer = { x: e.clientX, y: e.clientY };
  };
  const onPointerLeave = () => {
    pointer = null;
  };
  window.addEventListener("pointermove", onPointerMove, { passive: true });
  window.addEventListener("pointerleave", onPointerLeave, { passive: true });
  const renderFrame = (now) => {
    if (destroyed)
      return;
    const rect = element.getBoundingClientRect();
    const cssSize = Math.max(16, Math.round(Math.min(rect.width, rect.height) || 96));
    const dpr = window.devicePixelRatio || 1;
    const pixels = Math.min(1024, Math.max(32, Math.round(cssSize * dpr)));
    const mat = materialNameOf(opts.material);
    const timeS = opts.still ? 0 : (now - startedAt) / 1000;
    if (opts.still && mat === "flat") {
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
      const g = wasm.pointerGaze(pointer.x, pointer.y, rect.left, rect.top, rect.width, rect.height, opts.definition.eyes.x / 100, opts.definition.eyes.y / 100);
      hasTarget = true;
      tx = g[0];
      ty = g[1];
    }
    if (mat === "flat") {
      if (canvas.parentElement !== element)
        element.replaceChildren(canvas);
      handle.stepAndPaintFlat(sharedRenderer, canvas, now, timeS, hasTarget, tx, ty, opts.holdGaze === true, pixels);
    } else if (!inFlight) {
      if (canvas.parentElement !== element)
        element.replaceChildren(canvas);
      inFlight = true;
      gpuInitPromise ??= Promise.resolve().then(() => sharedRenderer.initGpu()).catch(() => {});
      gpuInitPromise.then(() => handle.stepAndPaintGpu(sharedRenderer, canvas, now, timeS, hasTarget, tx, ty, opts.holdGaze === true, pixels)).finally(() => {
        inFlight = false;
      });
    }
  };
  const loop = (now) => {
    if (destroyed)
      return;
    renderFrame(now);
    if (!opts.still) {
      rafId = requestAnimationFrame(loop);
    }
  };
  rafId = requestAnimationFrame(loop);
  return {
    update(partial) {
      if (destroyed)
        return;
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
      window.removeEventListener("pointermove", onPointerMove);
      window.removeEventListener("pointerleave", onPointerLeave);
      handle.free();
      element.replaceChildren();
    }
  };
}
export {
  fluffy,
  glass,
  mountAvatar
};
