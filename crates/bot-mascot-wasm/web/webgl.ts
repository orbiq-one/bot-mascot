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

export type EyeMarkJson =
  | { shape: 'pill'; x: number; y: number; width: number; height: number; radius: number }
  | { shape: 'arc'; d: string; strokeWidth: number }
  | { shape: 'path'; d: string };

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

export type OverlayShapeJson =
  | {
      kind: 'mark';
      d: string;
      evenOdd: boolean;
      matrix: [number, number, number, number, number, number];
      capsule?: [number, number];
      box?: [number, number, number, number];
      fill?: string;
    }
  | {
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
  capsule?: { radius: number; halfHeight: number };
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

const SOCKET_TILE = 96;
const SOCKET_PAD = 3.8;
const SOCKET_RISE = 0.8;
const MIN_PIXELS = 32;
const MAX_PIXELS = 1024;
/** Edge of each half of the paint map in pixels; front and back both cover the 0 0 100 100 viewBox. */
const PAINT_SIZE = 512;
const MAX_PAINT_MAPS = 16;
const ROOT_PASSES = 4;

interface FluffyDetail {
  cell: number;
  shells: number;
  drawnShells: number;
  strandPasses: number;
  fineSockets: boolean;
  fewerReads: boolean;
}

function fluffyDetail(scale: number): FluffyDetail {
  if (scale < 0.72) {
    return { cell: 2.35, shells: 4, drawnShells: 3, strandPasses: 2, fineSockets: false, fewerReads: true };
  }
  if (scale < 1.35) {
    return { cell: 1.9, shells: 5, drawnShells: 4, strandPasses: 3, fineSockets: false, fewerReads: true };
  }
  return { cell: 1.55, shells: 5, drawnShells: 5, strandPasses: ROOT_PASSES, fineSockets: true, fewerReads: false };
}

function rootsIn(total: number, passes: number): number {
  return Math.floor((total * passes) / ROOT_PASSES);
}

function exposedHeight(w: number, h: number): number {
  const openness = Math.max(0, Math.min(1, h / w - 1));
  return 0.8 - 0.175 * openness;
}

function compileShader(gl: WebGL2RenderingContext, type: number, src: string): WebGLShader {
  const sh = gl.createShader(type)!;
  gl.shaderSource(sh, src);
  gl.compileShader(sh);
  if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
    const log = gl.getShaderInfoLog(sh) || 'shader compile error';
    gl.deleteShader(sh);
    throw new Error(log);
  }
  return sh;
}

function linkProgram(gl: WebGL2RenderingContext, vsSrc: string, fsSrc: string): WebGLProgram {
  const vs = compileShader(gl, gl.VERTEX_SHADER, vsSrc);
  const fs = compileShader(gl, gl.FRAGMENT_SHADER, fsSrc);
  const prog = gl.createProgram()!;
  gl.attachShader(prog, vs);
  gl.attachShader(prog, fs);
  gl.linkProgram(prog);
  gl.deleteShader(vs);
  gl.deleteShader(fs);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
    const log = gl.getProgramInfoLog(prog) || 'program link error';
    gl.deleteProgram(prog);
    throw new Error(log);
  }
  return prog;
}

// ============================================================================
// Procedural textures (1:1 with Rust fluffy/renderer.rs and socket.rs)
// ============================================================================

function buildFiberTileCanvas(): HTMLCanvasElement {
  const size = 128;
  const c = document.createElement('canvas');
  c.width = size;
  c.height = size;
  const ctx = c.getContext('2d')!;
  ctx.fillStyle = '#252525';
  ctx.fillRect(0, 0, size, size);
  ctx.lineCap = 'round';

  let seed = 9213 >>> 0;
  const rand = () => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return seed / 4294967296;
  };

  for (let i = 0; i < 1400; i++) {
    const x = rand() * size;
    const y = rand() * size;
    const angle =
      2.4 * Math.sin((y * Math.PI) / 32) +
      1.4 * Math.cos((x * Math.PI) / 32) +
      (rand() - 0.5) * 3.3;
    const dx = Math.cos(angle);
    const dy = Math.sin(angle);
    const length = 3 + rand() * 8;
    const curl = (rand() - 0.5) * length;
    const grey = Math.floor(55 + 200 * rand() + 0.5);
    ctx.strokeStyle = `rgb(${grey},${grey},${grey})`;
    ctx.lineWidth = 0.8 + rand() * 1.5;

    for (let ox = -size; ox <= size; ox += size) {
      for (let oy = -size; oy <= size; oy += size) {
        const sx = x + ox;
        const sy = y + oy;
        if (sx < -12 || sx > size + 12 || sy < -12 || sy > size + 12) continue;
        const mx = sx + dx * length * 0.5 - dy * curl * 0.35;
        const my = sy + dy * length * 0.5 + dx * curl * 0.35;
        const ex = sx + dx * length;
        const ey = sy + dy * length;
        ctx.beginPath();
        ctx.moveTo(sx, sy);
        ctx.quadraticCurveTo(mx, my, ex, ey);
        ctx.stroke();
      }
    }
  }
  return c;
}

function buildRootVolume(side: number): Uint8Array {
  const roots = new Uint8Array(side * side * side);
  let seed = 73021 >>> 0;
  for (let i = 0; i < roots.length; i++) {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    roots[i] = seed >>> 24;
  }
  return roots;
}

let socketCanvas: HTMLCanvasElement | null = null;
let socketCtx: CanvasRenderingContext2D | null = null;

function buildSocketTile(eye: MaterialEyeInfo): Uint8Array {
  if (!socketCanvas) {
    socketCanvas = document.createElement('canvas');
    socketCanvas.width = SOCKET_TILE;
    socketCanvas.height = SOCKET_TILE;
    socketCtx = socketCanvas.getContext('2d', { willReadFrequently: true })!;
  }
  const ctx = socketCtx!;
  const size = SOCKET_TILE;
  const scale = size / eye.span;
  const exposure = exposedHeight(eye.w, eye.h);

  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, size, size);
  ctx.translate(size / 2, size / 2);
  ctx.scale(scale, scale * exposure);
  ctx.translate(-eye.cx, -eye.cy);
  ctx.fillStyle = '#ffffff';
  ctx.strokeStyle = '#ffffff';
  ctx.lineCap = 'round';

  const m = eye.mark;
  if (m.shape === 'pill') {
    const r = Math.min(m.radius, m.width / 2, m.height / 2);
    ctx.beginPath();
    ctx.moveTo(m.x + r, m.y);
    ctx.arcTo(m.x + m.width, m.y, m.x + m.width, m.y + m.height, r);
    ctx.arcTo(m.x + m.width, m.y + m.height, m.x, m.y + m.height, r);
    ctx.arcTo(m.x, m.y + m.height, m.x, m.y, r);
    ctx.arcTo(m.x, m.y, m.x + m.width, m.y, r);
    ctx.closePath();
    ctx.fill();
  } else if (m.shape === 'arc') {
    ctx.lineWidth = m.strokeWidth;
    ctx.stroke(new Path2D(m.d));
  } else {
    ctx.fill(new Path2D(m.d));
  }

  const rgba = ctx.getImageData(0, 0, size, size).data;
  const coverage = new Uint8Array(size * size);
  const cap = Math.min(1, eye.w / eye.h);
  const denom = (scale * eye.h * exposure) / 2;

  for (let y = 0; y < size; y++) {
    const v = Math.min(0.9999, Math.abs((y + 0.5 - size / 2) / Math.max(1e-4, denom)));
    const capY = Math.max(0, (v - 1 + cap) / cap);
    const stadium = Math.sqrt(Math.max(0, 1 - capY * capY));
    const oval = Math.pow(Math.max(0, 1 - Math.pow(v, 2.2)), 1 / 2.2);
    const taper = eye.h > eye.w ? Math.min(1, oval / Math.max(1e-4, stadium)) : 1;
    const cant = 0.04 * Math.max(0, 1 - cap) * (y + 0.5 - size / 2);
    for (let x = 0; x < size; x++) {
      const source = (x + 0.5 - size / 2 - cant) / taper + size / 2 - 0.5;
      const i = Math.floor(source);
      if (i < 0 || i + 1 >= size) continue;
      const offset = 4 * (y * size + i) + 3;
      const a0 = rgba[offset];
      const a1 = rgba[offset + 4];
      coverage[y * size + x] = Math.floor(a0 + (a1 - a0) * (source - i) + 0.5);
    }
  }

  const distance = new Float32Array(size * size);
  distance.fill(size);
  for (let i = size + 1; i < distance.length - size - 1; i++) {
    const a = coverage[i] / 255;
    const inside = a >= 0.5;
    if (
      (a > 0 && a < 1) ||
      (coverage[i - 1] >= 128) !== inside ||
      (coverage[i + 1] >= 128) !== inside ||
      (coverage[i - size] >= 128) !== inside ||
      (coverage[i + size] >= 128) !== inside
    ) {
      distance[i] = Math.abs(a - 0.5);
    }
  }

  const sqrt2 = Math.SQRT2;
  for (const step of [1, -1]) {
    for (let j = 1; j < size - 1; j++) {
      for (let k = 1; k < size - 1; k++) {
        const i = step === 1 ? j * size + k : (size - 1 - j) * size + (size - 1 - k);
        const prev = i - size * step;
        const adj = i - step;
        let d = distance[i];
        const da = distance[adj] + 1;
        const dp = distance[prev] + 1;
        const d1 = distance[prev - 1] + sqrt2;
        const d2 = distance[prev + 1] + sqrt2;
        if (da < d) d = da;
        if (dp < d) d = dp;
        if (d1 < d) d = d1;
        if (d2 < d) d = d2;
        distance[i] = d;
      }
    }
  }

  const tile = new Uint8Array(size * size);
  for (let i = 0; i < tile.length; i++) {
    const signed = ((coverage[i] >= 128 ? -1 : 1) * distance[i]) / scale;
    const norm = Math.max(0, Math.min(1, 0.5 + signed / (2 * SOCKET_PAD)));
    tile[i] = Math.floor(255 * norm + 0.5);
  }
  return tile;
}

// ============================================================================
// GLSL ES 3.00 Shaders (1:1 port of fluffy.wgsl and glass.wgsl)
// ============================================================================

const FLUFFY_VS = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;

layout(location = 0) in vec3 a_position;
layout(location = 1) in vec3 a_normal;
layout(location = 2) in vec2 a_seed;

uniform mat3 u_view;
uniform vec3 u_pivot;
uniform float u_radius;
uniform vec3 u_extent;
uniform float u_shell;
uniform float u_strandWidth;
uniform int u_pass;
uniform vec4 u_eyeRegion0;
uniform vec4 u_eyeRegion1;
uniform vec4 u_eyeSize;
uniform vec4 u_mouth;     // middle of the corners, half width (0 = no mouth), sag of the upper lip
uniform vec2 u_mouthOpen; // opening below it, lip radius
uniform sampler2D u_eyeField;

out vec3 v_p;
out vec3 v_n;
out vec3 v_v;
out vec3 v_pilePos;
out vec3 v_lean;
out float v_tip;
out float v_variation;
out float v_across;
out float v_pocketDepth;
out vec3 v_root;

const int BODY = 0;
const int SHELL = 1;
const int STRAND = 2;
const float FAR = 3.8;

// Roughly how far a point on the front is from the mouth's edge, viewBox units.
float mouthDistance(vec3 p) {
  if (u_mouth.z <= 0.0 || p.z <= 0.0) return FAR;
  vec2 q = p.xy - u_mouth.xy;
  float t = clamp(q.x / u_mouth.z, -1.0, 1.0);
  float upper = u_mouth.w * (1.0 - t * t);
  float lower = upper + u_mouthOpen.x * (1.0 - t * t * t * t);
  float dy = max(max(upper - q.y, q.y - lower), 0.0);
  float dx = max(abs(q.x) - u_mouth.z, 0.0);
  return length(vec2(dx, dy)) - u_mouthOpen.y;
}

struct SocketRes { float d; vec2 uv; vec3 local; };

SocketRes socketDistance(vec3 p, vec3 normal) {
  SocketRes res;
  res.d = FAR;
  res.uv = vec2(0.0);
  res.local = vec3(0.0);
  if (normal.z < 0.03 || p.z < -0.05) return res;
  for (int i = 0; i < 2; i++) {
    vec4 e = (i == 0) ? u_eyeRegion0 : u_eyeRegion1;
    vec2 es = (i == 0) ? u_eyeSize.xy : u_eyeSize.zw;
    vec2 delta = p.xy - e.xy;
    if (e.z > 0.0 && p.z <= e.w && max(abs(delta.x), abs(delta.y)) < e.z * 0.49) {
      vec2 coords = delta / e.z;
      vec2 sampleUv = (coords + 0.5 + vec2(float(i), 0.0)) * vec2(0.5, 1.0);
      float d = (textureLod(u_eyeField, sampleUv, 0.0).r - 0.5) * 7.6;
      if (d >= 3.77) continue;
      res.uv = sampleUv;
      vec2 lxy = 2.0 * delta / max(es, vec2(0.01));
      float lz = smoothstep(0.35, 1.5, es.y / max(0.01, es.x));
      res.local = vec3(lxy, lz);
      res.d = d * mix(1.5, 1.0, lz);
      return res;
    }
  }
  return res;
}

void main() {
  mat3 viewT = transpose(u_view);
  vec3 n = normalize(a_normal);
  vec3 p = a_position;
  vec3 rounded = (a_position - u_pivot) / u_extent;
  vec3 shadingNormal = normalize(n + 0.78 * rounded);
  vec3 pilePosition = a_position;

  float wave = 0.21 * sin(dot(a_position, vec3(0.11, 0.045, 0.08)))
             + 0.14 * sin(0.13 * a_position.y - 0.07 * a_position.z);
  float angle = 0.22 + 0.94 * (u_view * shadingNormal).x + wave;
  vec3 sweep = viewT * vec3(sin(angle), cos(angle), 0.18);
  vec3 lean = sweep - n * dot(n, sweep);

  SocketRes sock = socketDistance(a_position, n);
  float d = sock.d;
  vec3 local = sock.local;
  float seat = min(1.55, max(0.0, a_position.z) * 0.40);
  float dome = sqrt(max(0.0, 1.0 - dot(local.xy, local.xy)));
  float cap = mix(smoothstep(0.0, 1.3, -d), dome, local.z) * smoothstep(-0.15, 0.38, -d);
  float floorDepth = 1.0 - smoothstep(-0.15, 1.65, d);
  p.z += seat * (0.56 * cap - 0.98 * floorDepth);

  float loft = mix(0.07, 1.0, smoothstep(0.75, 3.7, d))
             * mix(0.10, 1.0, smoothstep(-0.2, 3.4, mouthDistance(a_position)));
  float lip = smoothstep(-0.10, 1.0, d) * (1.0 - smoothstep(1.0, 2.85, d));
  if (u_pass == BODY) {
    p.z += seat * 0.15 * lip;
  }
  pilePosition.z = p.z;

  float tip = 0.0;
  float variation = 0.5;
  float across = 0.0;
  if (u_pass == SHELL) {
    p += n * u_shell * 1.10 * loft;
    p += lean * (1.05 * u_shell * loft);
  } else if (u_pass == STRAND) {
    int vid = gl_VertexID;
    tip = float(vid / 2) / 3.0;
    across = float(vid % 2) * 2.0 - 1.0;
    vec3 upRef = abs(n.y) < 0.93 ? vec3(0.0, 1.0, 0.0) : vec3(1.0, 0.0, 0.0);
    vec3 tangent = normalize(cross(n, upRef));
    vec3 bitangent = cross(n, tangent);
    float flow = 2.3 * sin(0.24 * p.x + 0.13 * p.z + sin(0.22 * p.y))
               + 1.3 * sin(0.32 * p.y - 0.15 * p.x);
    float sAngle = flow + (a_seed.x - 0.5) * 2.6;
    vec3 comb = lean + 0.24 * (tangent * cos(sAngle) + bitangent * sin(sAngle));
    if (d < 3.5) {
      vec2 radial = normalize(local.xy * vec2(1.7, 1.0) + vec2(0.001));
      vec2 alongEdge = vec2(-radial.y, radial.x);
      float sgn = dot(comb.xy, alongEdge) < 0.0 ? -1.0 : 1.0;
      comb = vec3(mix(comb.xy, alongEdge * sgn, 0.88 * (1.0 - smoothstep(0.4, 3.5, d))), comb.z);
    }
    vec3 bend = cross(n, comb);
    float len = mix(1.6, 3.8, a_seed.y) * loft;
    vec3 direction = n * (0.30 + 0.18 * tip)
                   + comb * (0.93 - 0.12 * tip)
                   + bend * (a_seed.x - 0.5) * 0.45 * tip;
    pilePosition += comb * (0.7 * len * tip);
    p += n * 0.52 * loft;
    float width = (0.073 + 0.11 * a_seed.y) * u_strandWidth;
    p += 0.065 * n + len * tip * direction;
    vec3 screenDir = u_view * (direction + 0.06 * comb);
    vec2 widthDir = normalize(vec2(-screenDir.y, screenDir.x) + vec2(0.0001, 0.0));
    p += viewT * vec3(widthDir * across * width * (1.0 - 0.94 * tip), 0.0);
    shadingNormal = normalize(shadingNormal + 0.19 * comb);
    variation = a_seed.x;
  }

  vec3 projected = u_view * (p - u_pivot);
  gl_Position = vec4(projected.x / u_radius, -projected.y / u_radius, -projected.z / u_radius, 1.0);
  v_p = vec3(p.xy, a_position.z);
  v_n = u_view * shadingNormal;
  v_v = a_normal;
  v_pilePos = pilePosition;
  v_lean = lean;
  v_root = a_position;
  v_tip = tip;
  v_variation = variation;
  v_across = across;
  v_pocketDepth = dot(a_position - p, n) / max(0.01, seat);
}
`;

const FLUFFY_FS = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
precision highp sampler3D;

uniform mat3 u_view;
uniform vec3 u_color;
uniform vec3 u_ink;
uniform float u_shell;
uniform int u_pass;
uniform int u_fewerReads;
uniform int u_finish;
uniform vec4 u_eyeRegion0;
uniform vec4 u_eyeRegion1;
uniform vec4 u_eyeSize;
uniform sampler2D u_pileTex;
uniform sampler2D u_eyeField;
uniform sampler3D u_brushedPile;
uniform sampler2D u_dyeRamp;
uniform sampler2D u_paintMap;
uniform float u_paintLod; // -1 = no paint

in vec3 v_p;
in vec3 v_n;
in vec3 v_v;
in vec3 v_pilePos;
in vec3 v_lean;
in float v_tip;
in float v_variation;
in float v_across;
in float v_pocketDepth;
in vec3 v_root;

out vec4 fragColor;

const int BODY = 0;
const int SHELL = 1;
const int STRAND = 2;
const float FAR = 3.8;
const float DYE_RAMP_RANGE = 2.4;
const int FINISH_MATTE = 1;

// Matte: the body with no pile, lit like clay. d is the distance to the nearer eye's contour.
vec3 matteSurface(vec3 color, vec3 n, vec3 light, float d) {
  float wrap = clamp((dot(n, light) + 0.8) / 1.8, 0.0, 1.0);
  float sky = 0.5 - 0.5 * n.y;
  vec3 lit = color * (0.66 + 0.40 * wrap * wrap + 0.05 * sky);
  lit = mix(lit * lit, lit, 0.55 + 0.45 * wrap);
  return lit * (1.0 - 0.22 * (1.0 - smoothstep(-0.1, 1.7, d)));
}

// Features and mouth, projected along z (premultiplied sRGB): the map's left half onto the front, its
// right half, which has only the parts colored as a whole, onto the back.
vec4 surfacePaint(vec3 p) {
  if (u_paintLod < 0.0) return vec4(0.0);
  vec2 uv = vec2(clamp(p.x, 1.0, 99.0) / 200.0, p.y / 100.0);
  vec4 front = textureLod(u_paintMap, uv, u_paintLod);
  vec4 back = textureLod(u_paintMap, uv + vec2(0.5, 0.0), u_paintLod);
  return mix(back, front, smoothstep(0.0, 0.6, p.z));
}

vec3 dyedFur(vec3 color, float diffuseLevel, float fiberLight, float pileFill) {
  float value = max(color.r, max(color.g, color.b));
  vec3 dye = color / max(value, 0.001);
  float weakest = min(dye.r, min(dye.g, dye.b));
  vec3 scatter = (1.0 - dye) * (0.09 + 0.91 * (dye - weakest)) * clamp(1.85 * fiberLight, 0.0, 1.0);
  float brightness = clamp(value * diffuseLevel + (0.35 + 0.65 * value) * fiberLight, 0.0, 1.0);
  return (dye + scatter) * brightness * pileFill;
}

struct SocketRes { float d; vec2 uv; vec3 local; };

SocketRes socketDistance(vec3 p, vec3 normal) {
  SocketRes res;
  res.d = FAR;
  res.uv = vec2(0.0);
  res.local = vec3(0.0);
  if (normal.z < 0.03 || p.z < -0.05) return res;
  for (int i = 0; i < 2; i++) {
    vec4 e = (i == 0) ? u_eyeRegion0 : u_eyeRegion1;
    vec2 es = (i == 0) ? u_eyeSize.xy : u_eyeSize.zw;
    vec2 delta = p.xy - e.xy;
    if (e.z > 0.0 && p.z <= e.w && max(abs(delta.x), abs(delta.y)) < e.z * 0.49) {
      vec2 coords = delta / e.z;
      vec2 sampleUv = (coords + 0.5 + vec2(float(i), 0.0)) * vec2(0.5, 1.0);
      float d = (textureLod(u_eyeField, sampleUv, 0.0).r - 0.5) * 7.6;
      if (d >= 3.77) continue;
      res.uv = sampleUv;
      vec2 lxy = 2.0 * delta / max(es, vec2(0.01));
      float lz = smoothstep(0.35, 1.5, es.y / max(0.01, es.x));
      res.local = vec3(lxy, lz);
      res.d = d * mix(1.5, 1.0, lz);
      return res;
    }
  }
  return res;
}

float fiberMap(vec3 p, vec3 n) {
  vec3 w = pow(abs(n), vec3(5.0));
  w /= max(0.001, w.x + w.y + w.z);
  float sx = texture(u_pileTex, p.zy / 16.0).r;
  float sy = texture(u_pileTex, p.xz / 16.0).r;
  float sz = texture(u_pileTex, p.xy / 16.0).r;
  return dot(w, vec3(sx, sy, sz));
}

float brushedHeight(vec3 pilePos, vec3 lean, int fewerReads) {
  vec3 uvw = pilePos / 15.0;
  vec3 stepUv = lean * 0.019;
  float locks = 4.0 * texture(u_brushedPile, uvw).r;
  if (fewerReads != 0) {
    locks += 5.0 * (texture(u_brushedPile, uvw + 1.4 * stepUv).r + texture(u_brushedPile, uvw - 1.4 * stepUv).r);
    locks += texture(u_brushedPile, uvw + 3.0 * stepUv).r + texture(u_brushedPile, uvw - 3.0 * stepUv).r;
  } else {
    for (int i = 1; i <= 3; i++) {
      vec3 delta = float(i) * stepUv;
      locks += (4.0 - float(i)) * (texture(u_brushedPile, uvw + delta).r + texture(u_brushedPile, uvw - delta).r);
    }
  }
  float tuft = texture(u_brushedPile, uvw * 0.42).r;
  return clamp(0.5 + 1.65 * (locks / 16.0 - 0.5) + 0.16 * (tuft - 0.5), 0.0, 1.0);
}

void main() {
  // A hair takes the color its root grows from.
  vec4 paint = surfacePaint(v_root);
  vec3 color = mix(u_color, paint.rgb / max(paint.a, 0.001), paint.a);
  vec3 n = normalize(v_n);
  vec3 vn = normalize(v_v);
  vec3 light = normalize(vec3(-0.52, -0.83, 0.62));
  float diffuse = dot(n, light);
  float wrap = clamp((diffuse + 0.65) / 1.65, 0.0, 1.0);
  float facingLight = clamp(0.66 + 0.34 * diffuse, 0.0, 1.0);
  float diffuseLevel = 0.87 + 0.13 * wrap;
  float sheen = 0.014 * wrap * wrap;
  float rimExposure = 1.0;

  float height = brushedHeight(v_pilePos, v_lean, u_fewerReads);
  float fibers = fiberMap(v_p, vn);
  SocketRes sock = socketDistance(v_p, vn);
  float d = sock.d;
  vec2 uv = sock.uv;
  vec3 local = sock.local;
  float aa = max(0.15, fwidth(d));

  if (u_pass == SHELL && d < 0.1) discard;
  if (u_pass == STRAND && d < 0.10 - 0.08 * v_variation) discard;

  float pileFill = 0.925 + 0.075 * smoothstep(0.22, 0.81, height);
  if (u_pass == STRAND) {
    float edge = min(1.0, abs(v_across));
    float glint = smoothstep(0.08, 0.82, v_tip) * (1.0 - 0.32 * edge * edge);
    diffuseLevel *= (0.935 + 0.11 * v_variation + 0.035 * clamp(v_tip, 0.0, 1.0));
    sheen += (0.012 + 0.20 * glint) * (0.44 + 0.56 * v_variation) * facingLight;
  } else {
    float layer = (u_pass == SHELL) ? u_shell : 0.0;
    if (u_pass == SHELL && height < 0.21 + 0.59 * layer) discard;
    diffuseLevel *= (0.895 + 0.16 * height + 0.035 * layer);
    sheen += (0.012 + 0.13 * smoothstep(0.41, 0.86, height) + 0.022 * layer) * facingLight;
    rimExposure = 0.80 + 0.34 * layer;
  }

  float grazing = 1.0 - smoothstep(0.09, 0.83, abs(n.z));
  float backlit = smoothstep(-0.20, 0.79, dot(n.xy, vec2(0.66, -0.75)));

  float upper = 0.0;
  float crease = 0.0;
  float pileRelief = 0.0;
  float contact = 0.0;
  float lipLight = 0.0;
  if (d < 3.7) {
    vec2 texel = 1.0 / vec2(textureSize(u_eyeField, 0));
    float gx = textureLod(u_eyeField, uv + vec2(texel.x, 0.0), 0.0).r
             - textureLod(u_eyeField, uv - vec2(texel.x, 0.0), 0.0).r;
    float gy = textureLod(u_eyeField, uv + vec2(0.0, texel.y), 0.0).r
             - textureLod(u_eyeField, uv - vec2(0.0, texel.y), 0.0).r;
    vec2 g = vec2(gx, gy);
    vec2 outward = g / max(length(g), 0.001);
    upper = dot(outward, normalize(vec2(0.96, -0.28)));
    float buried = smoothstep(-0.12, 0.82, v_pocketDepth);
    crease = (1.0 - smoothstep(-0.12, 1.65 + 1.30 * upper + 0.6 * (fibers - 0.5), d)) * mix(0.24, 1.0, buried);
    if (u_pass == STRAND) {
      pileRelief = ((v_tip - 0.46) * 0.16 + (fibers - 0.48) * 0.11) * (1.0 - smoothstep(1.5, 3.65, d));
    }
    contact = (1.0 - smoothstep(-0.04, 0.38, d)) * mix(0.35, 1.0, buried);
    float lip = smoothstep(0.03, 0.49, d) * (1.0 - smoothstep(1.10, 3.65, d));
    float gathered = clamp(0.22 - 0.52 * outward.x + 1.14 * outward.y, 0.0, 1.22);
    float tipLight = 0.14 + 0.22 * fibers;
    lipLight = tipLight * gathered * lip * mix(0.40, 1.0, local.z);
  }

  float occlusion = crease * (0.76 + 0.18 * upper);
  float fiberLight = (sheen + 0.46 * grazing * backlit * rimExposure) * (1.0 - crease) + lipLight;
  diffuseLevel = (diffuseLevel * (1.0 - 0.48 * occlusion) + pileRelief) * (1.0 - (0.36 + 0.04 * upper) * contact);

  float backing = diffuseLevel * pileFill;
  float exposure = backing * backing * (0.72 + 0.39 * wrap) + 1.45 * fiberLight * pileFill;
  vec4 ramp = textureLod(u_dyeRamp, vec2(exposure / DYE_RAMP_RANGE, 0.5), 0.0);
  vec3 base = ramp.rgb;
  if (ramp.a > 0.0) {
    base = mix(base, dyedFur(u_color, diffuseLevel, fiberLight, pileFill), ramp.a);
  }
  if (paint.a > 0.002) {
    base = mix(base, dyedFur(paint.rgb / paint.a, diffuseLevel, fiberLight, pileFill), paint.a);
  }

  if (u_finish == FINISH_MATTE) base = matteSurface(color, n, light, d);

  if (u_pass == BODY && d < 3.7) {
    vec2 curve = local.xy * 0.94;
    vec3 dome = normalize(vec3(curve, sqrt(max(0.02, 1.0 - dot(curve, curve)))));
    vec3 beadNormal = normalize(u_view * dome);
    vec2 key = beadNormal.xy - vec2(0.59, -0.865);
    key = vec2(key.x - 0.76 * key.y, key.y) / vec2(0.55, 0.70);
    vec2 fill = beadNormal.xy - vec2(0.61, -0.195);
    fill = vec2(fill.x - 0.37 * fill.y, fill.y) / vec2(0.47, 1.01);
    float stripLight = 0.38 * exp(-dot(key, key));
    float sideLight = 0.13 * exp(-dot(fill, fill));
    float coatBounce = 0.003 + 0.018 * pow(1.0 - clamp(beadNormal.z, 0.0, 1.0), 1.6);
    float inkValue = max(u_ink.r, max(u_ink.g, u_ink.b));
    vec3 bead = u_ink * sqrt(inkValue) * (0.40 + 0.24 * beadNormal.z + 0.24 * inkValue) + color * coatBounce;
    vec3 reflection = mix(vec3(1.0), color, 0.28) * stripLight + mix(vec3(1.0), color, 0.72) * sideLight;
    bead += reflection * smoothstep(-0.12, 0.55, -d);
    base = mix(bead, base, smoothstep(-aa * 0.5, aa * 0.5, d));
  }

  fragColor = vec4(base, 1.0);
}
`;

const METAL_VS = `#version 300 es
precision highp float;
const vec2 POS[3] = vec2[](vec2(-1., -1.), vec2(3., -1.), vec2(-1., 3.));
out vec2 vNdc;
void main() {
  gl_Position = vec4(POS[gl_VertexID], 0., 1.);
  vNdc = POS[gl_VertexID];
}`;

const METAL_FS = `#version 300 es
precision highp float;
precision highp int;

in vec2 vNdc;
out vec4 result;

uniform highp sampler3D volumeField; // R16F 3D SDF (positive inside, z >= 0 mirrored)
uniform highp sampler2D eyeField;    // socket.ts signed distance tiles
uniform vec3 boxMin;                 // (x0, y0, z0) in viewBox units
uniform vec3 boxSpan;                // (spanX, spanY, spanZ) in viewBox units
uniform vec2 voxelStep;              // (stepXY, stepZ) for smooth normal gradients
uniform vec3 pivot;                  // (cx, cy, 0) in viewBox units
uniform float radius;                // half-size of orthographic render square, viewBox units
uniform float pixelSize;             // viewBox units per pixel
uniform int isCapsule;               // 1 for state marks (thinking dots / blocked bar)
uniform vec2 capsuleDims;            // (radius, halfStem) for capsule marks
uniform mat3 view;                   // yaw-then-pitch rotation matrix (model -> screen, Y-down)
uniform vec3 color;                  // body sRGB color (0..1)
uniform vec3 ink;                    // eye ink sRGB color (0..1)
uniform vec4 eyeRegion[2];           // face-plane center, square span, max host depth
uniform vec2 eyeSize[2];

uniform highp sampler2D paintMap;    // features and mouth from the front, premultiplied sRGB
uniform float paintLod;              // its mip level, -1 = no paint
uniform int twoSided;                // 1 when the field spans both sides instead of mirroring the front

const float FAR = 3.8;

// Exact 3D Signed Distance (negative inside, positive outside) directly from Volume.parts.
float mapSDF(vec3 p) {
  if (isCapsule == 1) {
    vec3 q = p - pivot;
    q.y -= clamp(q.y, -capsuleDims.y, capsuleDims.y);
    return length(q) - capsuleDims.x;
  }
  vec3 q = vec3(p.x, p.y, twoSided == 1 ? p.z : abs(p.z));
  vec3 boxMax = boxMin + boxSpan;
  vec3 cl = clamp(q, boxMin, boxMax);
  vec3 outVec = q - cl;
  float outDist = length(outVec);

  vec3 texSize = vec3(textureSize(volumeField, 0));
  vec3 norm = (cl - boxMin) / boxSpan;
  vec3 uvw = (norm * (texSize - 1.0) + 0.5) / texSize;
  float sdInsidePos = texture(volumeField, uvw).r;

  if (outDist > 0.0001) {
    return max(-sdInsidePos, 0.0) + outDist;
  }
  return -sdInsidePos;
}

vec4 surfacePaint(vec3 p) {
  if (paintLod < 0.0) return vec4(0.0);
  vec2 uv = vec2(clamp(p.x, 1.0, 99.0) / 200.0, p.y / 100.0);
  vec4 front = textureLod(paintMap, uv, paintLod);
  vec4 back = textureLod(paintMap, uv + vec2(0.5, 0.0), paintLod);
  return mix(back, front, smoothstep(0.0, 0.6, p.z));
}

vec3 calcNormalStride(vec3 p, float mult) {
  if (isCapsule == 1) {
    const float e = 0.12;
    return normalize(vec3(
      mapSDF(p + vec3(e, 0., 0.)) - mapSDF(p - vec3(e, 0., 0.)),
      mapSDF(p + vec3(0., e, 0.)) - mapSDF(p - vec3(0., e, 0.)),
      mapSDF(p + vec3(0., 0., e)) - mapSDF(p - vec3(0., 0., e))
    ));
  }
  float hx = voxelStep.x * mult;
  float hz = voxelStep.y * mult;
  vec3 g = vec3(
    (mapSDF(p + vec3(hx, 0., 0.)) - mapSDF(p - vec3(hx, 0., 0.))) / hx,
    (mapSDF(p + vec3(0., hx, 0.)) - mapSDF(p - vec3(0., hx, 0.))) / hx,
    (mapSDF(p + vec3(0., 0., hz)) - mapSDF(p - vec3(0., 0., hz))) / hz
  );
  float len = length(g);
  return len > 1e-5 ? g / len : vec3(0.0, 0.0, 1.0);
}

vec3 calcNormal(vec3 p) {
  return calcNormalStride(p, 0.90);
}

// 4-tap SDF ambient occlusion for crisp machined crevices and multi-part joints.
float calcAO(vec3 p, vec3 n) {
  if (isCapsule == 1) return 1.0;
  float ao = 1.0;
  float w = 0.62;
  for (int i = 1; i <= 4; i++) {
    float fi = float(i);
    float dist = 0.52 * fi + 0.24 * fi * fi;
    float d = mapSDF(p + n * dist);
    ao -= clamp((dist - d) / dist, 0.0, 1.0) * w;
    w *= 0.54;
  }
  return clamp(ao, 0.28, 1.0);
}

// Eye socket distance field (same coordinates as fluffy and glass).
float socketDistance(vec3 p, vec3 normal, out vec2 uv, out vec3 local) {
  uv = vec2(0.);
  local = vec3(0.);
  if (normal.z < 0.05 || p.z < 0.0) return FAR;
  for (int i = 0; i < 2; i++) {
    vec4 e = eyeRegion[i];
    vec2 delta = p.xy - e.xy;
    if (e.z > 0. && p.z <= e.w + 5.0 && max(abs(delta.x), abs(delta.y)) < e.z * 0.49) {
      vec2 coords = delta / e.z;
      vec2 sampleUV = (coords + 0.5 + vec2(float(i), 0.)) * vec2(0.5, 1.0);
      float d = (textureLod(eyeField, sampleUV, 0.).r - 0.5) * 7.6;
      if (d >= 3.6) continue;
      uv = sampleUV;
      local.xy = 2.0 * delta / max(eyeSize[i], vec2(0.01));
      local.z = smoothstep(0.35, 1.5, eyeSize[i].y / max(0.01, eyeSize[i].x));
      return d;
    }
  }
  return FAR;
}

// Smooth studio softbox lobe with roughness-aware feathering.
float softbox(vec3 dir, vec3 center, vec2 halfSize, float softness, float tilt) {
  vec3 c = normalize(center);
  float f = dot(dir, c);
  if (f <= 0.05) return 0.0;
  vec3 up = abs(c.y) < 0.92 ? vec3(0., -1., 0.) : vec3(1., 0., 0.);
  vec3 u = normalize(cross(up, c));
  vec3 v = cross(c, u);
  vec2 proj = vec2(dot(dir, u), dot(dir, v)) / max(f, 0.22);
  float ct = cos(tilt), st = sin(tilt);
  proj = mat2(ct, -st, st, ct) * proj;
  vec2 q = abs(proj) - halfSize;
  float dist = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0);
  return 1.0 - smoothstep(-softness, softness, dist);
}

// Conductor Fresnel with subtle F82 edge-tint dip near ~80 deg grazing.
vec3 fresnelMetal(float cosTheta, vec3 F0) {
  float x = clamp(1.0 - cosTheta, 0.0, 1.0);
  float x2 = x * x;
  float x5 = x2 * x2 * x;
  vec3 schlick = F0 + (vec3(1.0) - F0) * x5;
  // cosTheta * (1 - cosTheta)^5 peaks at ~0.067 around cosTheta = 1/6 (~80 deg).
  float f82Dip = (cosTheta * x5) / 0.067;
  vec3 edgeDarken = mix(vec3(0.18), vec3(0.08), F0);
  return max(schlick - edgeDarken * f82Dip * F0, F0 * 0.12);
}

// Subtle procedural 3D brushed-metal grain in model space (locks to the body as it turns).
float hash12(vec2 p) {
  vec3 p3 = fract(vec3(p.xyx) * 0.1031);
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.x + p3.y) * p3.z);
}

float valueNoise2(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  return mix(
    mix(hash12(i + vec2(0.0, 0.0)), hash12(i + vec2(1.0, 0.0)), u.x),
    mix(hash12(i + vec2(0.0, 1.0)), hash12(i + vec2(1.0, 1.0)), u.x),
    u.y
  );
}

// Fine horizontal machined hairline brush grain (high frequency in Y, elongated cleanly in X/Z).
float brushGrain(vec3 p) {
  vec3 q = p - pivot;
  float horiz = q.x * 0.055 + q.z * 0.055;
  float g1 = valueNoise2(vec2(horiz, q.y * 4.80));
  float g2 = valueNoise2(vec2(horiz * 2.1 + 17.1, q.y * 10.50));
  return (g1 * 0.62 + g2 * 0.38) - 0.5;
}

// High-contrast photographic studio light tent (Y-down screen space: -Y is up, +Z is toward viewer).
// Parameterized by roughness r in [0..1] so the same physical light setup yields both crisp polish
// reflections and silky satin anisotropic metallic sheen.
vec3 sampleMetalEnv(vec3 dirS, float r) {
  vec3 d = normalize(dirS);
  // Gently tilted horizon creates a dynamic diagonal metallic sweep across upright faces.
  float h = -d.y - 0.18 * d.x;
  float blur = mix(0.045, 0.38, r);

  // Sculpted studio cyclorama: dark floor -> luminous horizon bounce -> deep dark contrast flag -> lit upper vault.
  vec3 darkFlag    = vec3(0.028, 0.032, 0.042);
  vec3 floorBounce = vec3(0.24, 0.25, 0.28);
  vec3 horizonGlow = vec3(0.56, 0.58, 0.64);
  vec3 upperVault  = vec3(0.20, 0.22, 0.27);

  float floorBand = smoothstep(-0.88, -0.26, h) * (1.0 - smoothstep(-0.22, 0.04, h));
  float darkBand  = smoothstep(-0.20, 0.02, h) * (1.0 - smoothstep(0.10, 0.38, h));
  float skyBand   = smoothstep(0.06, 0.62, h);

  vec3 col = mix(floorBounce, upperVault, skyBand);
  col = mix(col, horizonGlow, floorBand * mix(0.76, 0.40, r));
  // Deep negative-fill studio flag just across eye level gives unmistakable chrome/anodized depth & contrast.
  col = mix(col, darkFlag, darkBand * mix(0.92, 0.56, r));

  // Broad energy attenuation as roughness spreads light over a wider cone.
  float gain = mix(1.0, 0.34, r);

  // 1. Primary Overhead-Left Key Window (sweeps diagonally across the upper-left crown & cheek)
  float keyFront  = softbox(d, vec3(-0.44, -0.54, 0.72), vec2(0.46, 0.20), 0.11 + blur * 0.62, -0.48);
  // 2. Crisp Upper-Left Rim Softbox (catches upper-left bevel & curved top edges)
  float keyTop    = softbox(d, vec3(-0.46, -0.78, -0.42), vec2(0.68, 0.17), 0.09 + blur * 0.52, -0.32);
  // 3. Secondary Upper-Right Accent Strip (keeps the right shoulder gleaming)
  float rightFill = softbox(d, vec3(0.58, -0.46, 0.67), vec2(0.20, 0.40), 0.12 + blur * 0.58, 0.36);
  // 4. Vertical Left Side Strip (long sleek metallic streak down the left edge)
  float leftStrip = softbox(d, vec3(-0.92, -0.06, 0.38), vec2(0.13, 0.62), 0.09 + blur * 0.44, 0.08);
  // 5. Vertical Right Back-Rim Strip (crisp cool silver rim separating the right silhouette from #111)
  float rightRim  = softbox(d, vec3(0.88, -0.10, -0.46), vec2(0.17, 0.68), 0.10 + blur * 0.48, -0.06);
  // 6. Left Back-Rim Strip (separates left silhouette cleanly when turned)
  float leftRim   = softbox(d, vec3(-0.88, 0.08, -0.46), vec2(0.15, 0.58), 0.10 + blur * 0.48, 0.10);
  // 7. Soft Lower-Right Tabletop Kicker (gentle upward sheen on the lower bevel)
  float lowKick   = softbox(d, vec3(0.38, 0.72, 0.58), vec2(0.54, 0.16), 0.20 + blur * 0.72, 0.24);
  // 8. Top Crown Hair Light (lights ears, stems, hat tips and rims from behind)
  float crownRim  = softbox(d, vec3(0.06, -0.92, -0.38), vec2(0.64, 0.13), 0.10 + blur * 0.52, 0.06);

  // Subtle warm-key / cool-fill photographic color temperature contrast.
  vec3 warmLight = vec3(1.03, 1.00, 0.96);
  vec3 coolLight = vec3(0.94, 0.98, 1.05);

  col += warmLight * (keyFront * 2.75 + keyTop * 2.95 + lowKick * 0.75) * gain;
  col += coolLight * (rightFill * 1.50 + leftStrip * 2.25 + rightRim * 2.45 + leftRim * 2.05 + crownRim * 2.25) * gain;

  // Gentle front satin fill so the center of broad faces stays alive without washing out silver contrast.
  float frontSoft = pow(max(0.0, dot(d, normalize(vec3(-0.26, -0.38, 0.89)))), mix(4.6, 1.9, r));
  col += warmLight * frontSoft * mix(0.20, 0.42, r);

  return col;
}

// Evaluate dual-lobe anisotropic brushed metal reflection (satin brushed body + crisp machined polish).
vec3 shadeMetalSurface(vec3 nS, vec3 rdS, vec3 F0, float brush, float brushFade, float ao) {
  float cos1 = clamp(dot(-rdS, nS), 0.0, 1.0);
  vec3 F = fresnelMetal(cos1, F0);
  vec3 reflS = reflect(rdS, nS);

  // Anisotropic stretch perpendicular to horizontal brush lines (stretches highlights along screen-Y/up tangent).
  vec3 upRef = abs(nS.y) < 0.92 ? vec3(0.0, 1.0, 0.0) : vec3(1.0, 0.0, 0.0);
  vec3 tangentX = normalize(cross(upRef, nS));
  vec3 bitangentY = cross(nS, tangentX);

  float aniso = 0.080 * (1.0 - 0.18 * brush * brushFade);
  vec3 reflUp = normalize(reflS + bitangentY * aniso);
  vec3 reflDn = normalize(reflS - bitangentY * aniso);

  // Primary satin brushed metallic lobe (3-tap anisotropic filter).
  float rSatin = clamp(0.42 + 0.06 * brush * brushFade, 0.34, 0.56);
  vec3 satinEnv = 0.50 * sampleMetalEnv(reflS, rSatin) +
                  0.25 * sampleMetalEnv(reflUp, rSatin) +
                  0.25 * sampleMetalEnv(reflDn, rSatin);

  // Secondary crisp polished sheen lobe (gives razor-bright metallic bevel glints).
  float rPolish = clamp(0.075 + 0.03 * brush * brushFade, 0.05, 0.14);
  vec3 polishEnv = sampleMetalEnv(reflS, rPolish);

  // Blend satin body and crisp polish: bevels & grazing angles gleam sharper like machined chamfers.
  float polishMix = mix(0.42, 0.66, pow(1.0 - cos1, 1.7));
  vec3 env = mix(satinEnv, polishEnv, polishMix);

  // Subtle multi-scattering metallic bounce inside micro-roughness (keeps saturated alloys rich & luminous).
  float multiScatter = 0.095 * (0.45 + 0.55 * clamp(-nS.y * 0.5 + 0.5, 0.0, 1.0));
  vec3 col = F * env * (0.98 + 0.045 * brush * brushFade) + F0 * F0 * multiScatter;

  // Apply SDF ambient occlusion (darkens concave multi-part crevices).
  float specAO = mix(ao, ao * ao, 0.38);
  col *= mix(specAO, 1.0, pow(1.0 - cos1, 3.0) * 0.35);

  // Subtle metallic rim lift so even gunmetal/dark alloys separate cleanly from the dark #111 studio ground.
  float rim = pow(1.0 - cos1, 3.4);
  col += mix(F0, vec3(0.92, 0.96, 1.0), 0.40) * (rim * 0.25 * ao);

  return col;
}

// Map sRGB body color into physically pleasing metallic F0 reflectance across the whole palette:
// White -> polished silver/chrome, Gray -> titanium/gunmetal, Amber -> brushed gold,
// Orange -> anodized copper/orange, saturated colors -> vibrant anodized aluminum,
// dark colors -> gleaming obsidian/black chrome.
vec3 metalF0Of(vec3 srgb) {
  float maxC = max(srgb.r, max(srgb.g, srgb.b));
  float minC = min(srgb.r, min(srgb.g, srgb.b));
  float sat = maxC > 0.001 ? (maxC - minC) / maxC : 0.0;

  // Perceptual power 1.65 preserves exact orange/red/gold hue fidelity without rose/brown shift.
  vec3 lin = pow(clamp(srgb, 0.0, 1.0), vec3(1.65));

  // Neutral / achromatic colors get a subtle cool silver-titanium alloy cast.
  vec3 neutralTint = vec3(0.95, 0.98, 1.03);
  float neutralRefl = mix(0.22, 0.87, smoothstep(0.0, 0.92, pow(maxC, 1.35)));
  vec3 neutralMetal = neutralTint * neutralRefl;

  // Chromatic colors stay true to their chosen hue while carrying high conductor reflectance.
  vec3 pureLin = maxC > 0.02 ? lin / max(max(lin.r, max(lin.g, lin.b)), 0.001) : vec3(1.0);
  vec3 alloyHue = mix(pureLin, vec3(1.0), 0.02);
  float chromRefl = mix(0.44, 0.94, smoothstep(0.05, 0.85, maxC));
  vec3 chromMetal = alloyHue * chromRefl;

  // Warm gold/amber alloys naturally carry slightly higher metallic brilliance.
  float warmGold = smoothstep(0.35, 0.85, srgb.r) * smoothstep(0.25, 0.70, srgb.g) * (1.0 - smoothstep(0.25, 0.55, srgb.b));
  chromMetal *= mix(1.0, 1.06, warmGold);

  float satMix = smoothstep(0.04, 0.24, sat);
  return clamp(mix(neutralMetal, chromMetal, satMix), vec3(0.015), vec3(0.96));
}

// Trace one ray onto the exact 3D Volume SDF + 1-bounce self-reflection + countersunk eyes.
vec4 traceRay(vec2 screenXY, mat3 invView, vec3 bodyF0, float brushFade) {
  vec3 rdS = vec3(0.0, 0.0, -1.0);
  vec3 roS = vec3(screenXY, radius * 1.25);
  vec3 ro = pivot + invView * roS;
  vec3 rd = invView * rdS;

  vec3 oc = ro - pivot;
  float b = dot(oc, rd);
  float c = dot(oc, oc) - radius * radius;
  float disc = b * b - c;
  if (disc < 0.0) return vec4(0.0);

  float tMin = max(0.0, -b - sqrt(disc));
  float tMax = -b + sqrt(disc);
  float t = tMin;
  float tPrev = tMin;
  bool hit = false;

  for (int i = 0; i < 88; i++) {
    float d = mapSDF(ro + rd * t);
    if (d <= 0.004) {
      if (d <= 0.0) {
        hit = true;
        break;
      }
      float tProbe = min(tMax, t + 0.06);
      if (mapSDF(ro + rd * tProbe) <= 0.0) {
        tPrev = t;
        t = tProbe;
        hit = true;
        break;
      }
    }
    tPrev = t;
    t += max(d * 0.80, 0.06);
    if (t > tMax) break;
  }
  if (!hit) return vec4(0.0);

  // 6-step bisection for exact surface crossing and silky smooth normals.
  float lo = tPrev, hi = t;
  for (int i = 0; i < 6; i++) {
    float mid = 0.5 * (lo + hi);
    if (mapSDF(ro + rd * mid) <= 0.0) hi = mid;
    else lo = mid;
  }
  t = hi;

  vec3 p1 = ro + rd * t;
  vec3 n1 = calcNormal(p1);
  float ao = calcAO(p1, n1);
  vec4 paint = surfacePaint(p1);
  vec3 F0 = bodyF0;
  if (paint.a > 0.002) {
    // Bare metal is never dark; a dark feature is blackened, or nose and mouth would not read.
    vec3 c = paint.rgb / paint.a;
    float blackened = mix(0.16, 1.0, smoothstep(0.05, 0.50, max(c.r, max(c.g, c.b))));
    F0 = mix(bodyF0, metalF0Of(c) * blackened, paint.a);
  }

  // Subtle horizontal brushed-metal normal perturbation (fades smoothly at small sizes to prevent shimmer).
  float brush = brushGrain(p1);
  vec3 nMetal = n1;
  if (brushFade > 0.001) {
    float bUp = brushGrain(p1 + vec3(0.0, 0.08, 0.0));
    float slope = (bUp - brush) * 0.075 * brushFade;
    nMetal = normalize(n1 + vec3(0.0, slope, 0.0));
  }

  // --- Precision Countersunk Eye Bezel + Glossy Obsidian Bead ---
  float eyeMask = 0.0;
  vec3 eyeColor = vec3(0.0);
  float socketAO = 1.0;
  if (isCapsule == 0) {
    vec2 eyeUV;
    vec3 local;
    float dEye = socketDistance(p1, n1, eyeUV, local);
    if (dEye < 2.2) {
      // Sample eye SDF gradient to tilt the surrounding metal into a precision-milled chamfered bezel.
      vec2 texel = 1.0 / vec2(textureSize(eyeField, 0));
      vec2 grad = vec2(
        textureLod(eyeField, eyeUV + vec2(texel.x, 0.0), 0.0).r - textureLod(eyeField, eyeUV - vec2(texel.x, 0.0), 0.0).r,
        textureLod(eyeField, eyeUV + vec2(0.0, texel.y), 0.0).r - textureLod(eyeField, eyeUV - vec2(0.0, texel.y), 0.0).r
      );
      float gLen = length(grad);
      vec2 outward = gLen > 1e-4 ? grad / gLen : vec2(0.0, 1.0);

      // Chamfer bevel band around the eye mouth: smoothly tilts the metal normal inward toward the eye.
      float chamferWidth = mix(0.80, 1.25, local.z);
      float bezelBand = smoothstep(chamferWidth, 0.12, dEye) * smoothstep(-0.08, 0.24, dEye);
      float chamferSlope = mix(0.36, 0.56, local.z);
      nMetal = normalize(nMetal - vec3(outward * bezelBand * chamferSlope, 0.0));

      // Tight contact crease right where the eye bead meets the machined bezel.
      socketAO = 1.0 - 0.62 * (1.0 - smoothstep(-0.05, 0.40, dEye));

      if (dEye < 0.35) {
        vec2 curve = clamp(local.xy * 0.90, vec2(-0.96), vec2(0.96));
        vec3 dome = normalize(vec3(curve, sqrt(max(0.04, 1.0 - dot(curve, curve)))));
        vec3 beadN = normalize(view * dome);
        vec3 beadRefl = reflect(rdS, beadN);
        float beadKey = softbox(beadRefl, vec3(-0.48, -0.64, 0.60), vec2(0.24, 0.30), 0.10, -0.35);
        float beadFill = softbox(beadRefl, vec3(0.62, 0.42, 0.66), vec2(0.28, 0.22), 0.16, 0.30);
        float beadRim = pow(1.0 - clamp(beadN.z, 0.0, 1.0), 2.4);
        vec3 inkLin = pow(clamp(ink, 0.0, 1.0), vec3(2.2));
        eyeColor = inkLin * (0.26 + 0.54 * clamp(beadN.z, 0.0, 1.0)) +
                   vec3(1.0, 0.99, 0.97) * (beadKey * 1.55) +
                   mix(F0, vec3(1.0), 0.45) * (beadFill * 0.38 + beadRim * 0.22);
        float aa = max(0.10, pixelSize * 1.15);
        eyeMask = 1.0 - smoothstep(-aa * 0.5, aa * 0.5, dEye);
      }
    }
  }

  vec3 n1S = normalize(view * nMetal);
  vec3 col = shadeMetalSurface(n1S, rdS, F0, brush, brushFade, ao * socketAO);

  // --- Fast 1-Bounce Self-Reflection for Multi-Part Concave Geometry (Barbell, Mug, Sprout, etc.) ---
  if (isCapsule == 0 && eyeMask < 0.98) {
    vec3 reflM = normalize(reflect(rd, nMetal));
    if (dot(reflM, n1) > 0.12) {
      vec3 rOrigin = p1 + n1 * 0.45;
      if (mapSDF(rOrigin) > 0.08) {
        float s = 0.55;
        float sPrev = 0.0;
        bool selfHit = false;
        for (int i = 0; i < 20; i++) {
          float d = mapSDF(rOrigin + reflM * s);
          if (d <= 0.0) {
            selfHit = true;
            break;
          }
          sPrev = s;
          s += max(d * 0.85, 0.25);
          if (s > radius * 1.35) break;
        }
        if (selfHit) {
          float rLo = sPrev, rHi = s;
          for (int b = 0; b < 4; b++) {
            float mid = 0.5 * (rLo + rHi);
            if (mapSDF(rOrigin + reflM * mid) <= 0.0) rHi = mid;
            else rLo = mid;
          }
          vec3 p2 = rOrigin + reflM * rHi;
          vec3 n2S = normalize(view * calcNormalStride(p2, 1.25));
          vec3 refl2S = reflect(normalize(view * reflM), n2S);
          vec3 bounceEnv = sampleMetalEnv(refl2S, 0.42);
          float cos1 = clamp(dot(-rdS, n1S), 0.0, 1.0);
          vec3 F1 = fresnelMetal(cos1, F0);
          vec3 bounceCol = F1 * F0 * bounceEnv * 0.80;
          float blend = smoothstep(0.6, 3.0, rHi) * smoothstep(radius * 1.30, 3.5, rHi) * 0.62;
          col = mix(col, bounceCol, blend);
        }
      }
    }
  }

  // Soft photographic highlight roll-off (preserves rich metallic chroma in midtones, gleams smoothly at HDR peaks).
  float peak = max(col.r, max(col.g, col.b));
  if (peak > 0.0001) {
    // Filmic shoulder: bright linear response up to ~0.7, silky metallic roll-off into specular peaks.
    float mapped = (peak * (1.0 + 0.18 * peak)) / (1.0 + 0.72 * peak);
    mapped = clamp(mapped, 0.0, 1.0);
    col = col * (mapped / peak);
    // Subtle white-hot bloom only at the very brightest HDR softbox specular glints.
    float whiteRoll = smoothstep(1.55, 3.60, peak);
    col = mix(col, vec3(mapped), whiteRoll * 0.55);
  }

  if (eyeMask > 0.001) {
    float ePeak = max(eyeColor.r, max(eyeColor.g, eyeColor.b));
    vec3 eMapped = ePeak > 0.0001 ? eyeColor * ((ePeak / (1.0 + ePeak * 0.42)) / ePeak) : vec3(0.0);
    col = mix(col, eMapped, eyeMask);
  }

  col = pow(clamp(col, 0.0, 1.0), vec3(1.0 / 2.2));
  return vec4(col, 1.0);
}

void main() {
  vec2 screenXY = vec2(vNdc.x, -vNdc.y) * radius;
  mat3 invView = transpose(view);
  vec3 F0 = metalF0Of(color);
  float brushFade = smoothstep(0.95, 0.25, pixelSize);

  // Trigger 2x2 rotated-grid supersampling (RGSS) near silhouette edges for razor-crisp antialiasing.
  vec3 probePos = pivot + invView * vec3(screenXY, 0.0);
  float edgeDist = abs(mapSDF(probePos));

  if (pixelSize < 0.85 && edgeDist < max(4.5, pixelSize * 4.0)) {
    vec2 o1 = vec2( 0.375,  0.125) * pixelSize;
    vec2 o2 = vec2(-0.125,  0.375) * pixelSize;
    vec2 o3 = vec2(-0.375, -0.125) * pixelSize;
    vec2 o4 = vec2( 0.125, -0.375) * pixelSize;
    result = 0.25 * (
      traceRay(screenXY + o1, invView, F0, brushFade) +
      traceRay(screenXY + o2, invView, F0, brushFade) +
      traceRay(screenXY + o3, invView, F0, brushFade) +
      traceRay(screenXY + o4, invView, F0, brushFade)
    );
  } else {
    result = traceRay(screenXY, invView, F0, brushFade);
  }
}`;

const GLASS_VS = `#version 300 es
precision highp float;
precision highp int;
out vec2 v_ndc;
void main() {
  vec2 pos[3] = vec2[3](vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
  vec2 p = pos[gl_VertexID];
  gl_Position = vec4(p, 0.0, 1.0);
  v_ndc = p;
}
`;

const GLASS_FS = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
precision highp sampler3D;

uniform mat3 u_view;
uniform vec3 u_boxMin;
uniform float u_radius;
uniform vec3 u_boxSpan;
uniform float u_halfDepth;
uniform vec3 u_pivot;
uniform float u_bottomY;
uniform vec2 u_voxelStep;
uniform float u_pixelSize;
uniform vec3 u_color;
uniform vec3 u_ink;
uniform vec4 u_eyeRegion0;
uniform vec4 u_eyeRegion1;
uniform vec4 u_eyeSize;
uniform sampler3D u_volumeField;
uniform sampler2D u_eyeField;
uniform sampler2D u_paintMap; // features and mouth from the front, premultiplied sRGB
uniform float u_paintLod;     // its mip level, -1 = no paint
uniform vec2 u_capsule;       // radius and half stem of a state mark; radius 0 = the baked body
uniform int u_twoSided;       // 1 when the field spans both sides instead of mirroring the front

in vec2 v_ndc;
out vec4 fragColor;

const float FAR = 3.8;
const float IOR = 1.50;
const float F0 = 0.04;

float mapSdf(vec3 p) {
  if (u_capsule.x > 0.0) {
    vec3 c = p - u_pivot;
    c.y -= clamp(c.y, -u_capsule.y, u_capsule.y);
    return length(c) - u_capsule.x;
  }
  vec3 q = vec3(p.x, p.y, u_twoSided == 1 ? p.z : abs(p.z));
  vec3 boxMax = u_boxMin + u_boxSpan;
  vec3 cl = clamp(q, u_boxMin, boxMax);
  float outDist = length(q - cl);

  vec3 texSize = vec3(textureSize(u_volumeField, 0));
  vec3 norm = (cl - u_boxMin) / u_boxSpan;
  vec3 uvw = (norm * (texSize - 1.0) + 0.5) / texSize;
  float sdInsidePos = textureLod(u_volumeField, uvw, 0.0).r;

  if (outDist > 0.0001) return max(-sdInsidePos, 0.0) + outDist;
  return -sdInsidePos;
}

vec4 surfacePaint(vec3 p) {
  if (u_paintLod < 0.0) return vec4(0.0);
  vec2 uv = vec2(clamp(p.x, 1.0, 99.0) / 200.0, p.y / 100.0);
  vec4 front = textureLod(u_paintMap, uv, u_paintLod);
  vec4 back = textureLod(u_paintMap, uv + vec2(0.5, 0.0), u_paintLod);
  return mix(back, front, smoothstep(0.0, 0.6, p.z));
}

vec3 calcNormalStride(vec3 p, float mult) {
  if (u_capsule.x > 0.0) {
    vec3 c = p - u_pivot;
    c.y -= clamp(c.y, -u_capsule.y, u_capsule.y);
    return normalize(c);
  }
  float hx = u_voxelStep.x * mult;
  float hz = u_voxelStep.y * mult;
  vec3 g = vec3(
    (mapSdf(p + vec3(hx, 0.0, 0.0)) - mapSdf(p - vec3(hx, 0.0, 0.0))) / hx,
    (mapSdf(p + vec3(0.0, hx, 0.0)) - mapSdf(p - vec3(0.0, hx, 0.0))) / hx,
    (mapSdf(p + vec3(0.0, 0.0, hz)) - mapSdf(p - vec3(0.0, 0.0, hz))) / hz
  );
  float len = length(g);
  return len > 1e-5 ? g / len : vec3(0.0, 0.0, 1.0);
}

struct SocketRes { float d; vec2 uv; vec3 local; };

SocketRes socketDistance(vec3 p, vec3 normal) {
  SocketRes res;
  res.d = FAR;
  res.uv = vec2(0.0);
  res.local = vec3(0.0);
  if (normal.z < 0.05 || p.z < 0.0) return res;
  for (int i = 0; i < 2; i++) {
    vec4 e = (i == 0) ? u_eyeRegion0 : u_eyeRegion1;
    vec2 es = (i == 0) ? u_eyeSize.xy : u_eyeSize.zw;
    vec2 delta = p.xy - e.xy;
    if (e.z > 0.0 && p.z <= e.w + 2.5 && max(abs(delta.x), abs(delta.y)) < e.z * 0.49) {
      vec2 coords = delta / e.z;
      vec2 sampleUv = (coords + 0.5 + vec2(float(i), 0.0)) * vec2(0.5, 1.0);
      float d = (textureLod(u_eyeField, sampleUv, 0.0).r - 0.5) * 7.6;
      if (d >= 3.6) continue;
      res.uv = sampleUv;
      vec2 lxy = 2.0 * delta / max(es, vec2(0.01));
      float lz = smoothstep(0.35, 1.5, es.y / max(0.01, es.x));
      res.local = vec3(lxy, lz);
      res.d = d;
      return res;
    }
  }
  return res;
}

float softbox(vec3 dir, vec3 center, vec2 halfSize, float softness, float tilt) {
  vec3 c = normalize(center);
  float f = dot(dir, c);
  if (f <= 0.05) return 0.0;
  vec3 up = abs(c.y) < 0.92 ? vec3(0.0, -1.0, 0.0) : vec3(1.0, 0.0, 0.0);
  vec3 ux = normalize(cross(up, c));
  vec3 vx = cross(c, ux);
  vec2 proj = vec2(dot(dir, ux), dot(dir, vx)) / max(f, 0.25);
  float ct = cos(tilt);
  float st = sin(tilt);
  proj = mat2(ct, -st, st, ct) * proj;
  vec2 q = abs(proj) - halfSize;
  float dist = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0);
  return 1.0 - smoothstep(-softness, softness, dist);
}

float fresnelSchlick(float cosTheta) {
  return F0 + (1.0 - F0) * pow(clamp(1.0 - cosTheta, 0.0, 1.0), 5.0);
}

vec3 sampleOuterStudio(vec3 dirS, vec3 jewelTint) {
  vec3 d = normalize(dirS);
  float upFade = smoothstep(0.9, -0.9, d.y);
  vec3 baseRoom = mix(vec3(0.020), jewelTint * 0.14, 0.42) * (0.65 + 0.55 * upFade);
  float floorBounce = pow(clamp(d.y, 0.0, 1.0), 2.2);
  vec3 col = baseRoom + jewelTint * (0.42 * floorBounce);

  float keyMain = softbox(d, vec3(-0.60, -0.74, -0.30), vec2(0.70, 0.155), 0.090, -0.52);
  float keyRim = softbox(d, vec3(-0.24, -0.76, -0.60), vec2(0.70, 0.095), 0.075, -0.22);
  float leftShoulder = softbox(d, vec3(-0.94, -0.06, -0.32), vec2(0.105, 0.28), 0.078, 0.05);
  float leftHip = softbox(d, vec3(-0.88, 0.42, -0.24), vec2(0.095, 0.18), 0.085, -0.18);
  float rightDome = softbox(d, vec3(0.56, -0.70, -0.44), vec2(0.46, 0.085), 0.080, 0.42);
  float rightStrip = softbox(d, vec3(0.84, -0.18, -0.50), vec2(0.095, 0.52), 0.080, 0.14);

  float sideGlow = pow(clamp(1.0 - abs(d.z), 0.0, 1.0), 1.8) * (0.55 + 0.45 * smoothstep(0.6, -0.7, d.y));
  col += vec3(1.0) * (keyMain * 13.0 + keyRim * 8.0 + leftShoulder * 7.0 + leftHip * 4.5 + rightDome * 7.2 + rightStrip * 7.8);
  col += mix(jewelTint, vec3(0.95, 1.0, 1.0), 0.48) * (sideGlow * 1.15);
  return col;
}

vec3 sampleInternalStudio(vec3 posS, vec3 dirS, vec3 jewelTint, float isTir) {
  vec3 d = normalize(dirS);
  float upFade = smoothstep(1.0, -1.0, d.y);
  vec3 col = mix(vec3(0.022), jewelTint * 0.22, 0.55) * (0.65 + 0.50 * upFade);

  float floorRelY = (u_bottomY - u_pivot.y) + 2.8;
  if (d.y > -0.05) {
    float dySafe = max(d.y, 0.08);
    float tFloor = clamp((floorRelY - posS.y) / dySafe, 0.0, 260.0);
    vec3 fp = posS + d * tFloor;
    float r2 = dot(fp.xz, fp.xz) / (u_radius * u_radius * 0.60);
    float causticPool = exp(-r2 * 0.85);
    float hotCore = exp(-r2 * 2.4);
    float floorFade = smoothstep(-0.05, 0.42, d.y);
    col += jewelTint * (1.05 * causticPool + 0.48 * hotCore) * floorFade;
  }

  float upperLeft = pow(max(0.0, dot(d, normalize(vec3(-0.55, -0.72, -0.42)))), 3.2);
  float rightRim = pow(max(0.0, dot(d, normalize(vec3(0.82, -0.25, -0.52)))), 3.6);
  float leftRim = pow(max(0.0, dot(d, normalize(vec3(-0.88, 0.12, -0.46)))), 3.4);
  float topGlow = pow(max(0.0, dot(d, normalize(vec3(0.05, -0.92, -0.38)))), 3.0);

  float tirBoost = mix(0.92, 1.22, isTir);
  col += mix(jewelTint, vec3(1.0), 0.52) * (upperLeft * 1.45 + rightRim * 1.15 + leftRim * 1.05 + topGlow * 1.10) * tirBoost;
  return col;
}

vec4 traceRay(vec2 screenXy, mat3 invView, vec3 jewelTint, vec3 absorbSigma) {
  vec3 rdS = vec3(0.0, 0.0, -1.0);
  vec3 roS = vec3(screenXy, u_radius * 1.25);
  vec3 ro = u_pivot + invView * roS;
  vec3 rd = invView * rdS;

  vec3 oc = ro - u_pivot;
  float b = dot(oc, rd);
  float c = dot(oc, oc) - u_radius * u_radius;
  float disc = b * b - c;
  if (disc < 0.0) return vec4(0.0);

  float tMin = max(0.0, -b - sqrt(disc));
  float tMax = -b + sqrt(disc);
  float t = tMin;
  float tPrev = tMin;
  bool hit = false;

  for (int i = 0; i < 64; i++) {
    float d = mapSdf(ro + rd * t);
    if (d <= 0.004) {
      if (d <= 0.0) { hit = true; break; }
      float tProbe = min(tMax, t + 0.06);
      if (mapSdf(ro + rd * tProbe) <= 0.0) {
        tPrev = t;
        t = tProbe;
        hit = true;
        break;
      }
    }
    tPrev = t;
    t += max(d * 0.82, 0.08);
    if (t > tMax) break;
  }
  if (!hit) return vec4(0.0);

  float lo = tPrev;
  float hi = t;
  for (int i = 0; i < 6; i++) {
    float mid = 0.5 * (lo + hi);
    if (mapSdf(ro + rd * mid) <= 0.0) hi = mid; else lo = mid;
  }
  t = hi;

  vec3 p1 = ro + rd * t;
  vec3 n1 = calcNormalStride(p1, 0.90);
  vec3 n1S = normalize(u_view * n1);
  vec3 p1S = u_view * (p1 - u_pivot);
  float cos1 = clamp(dot(-rd, n1), 0.0, 1.0);
  float f1 = fresnelSchlick(cos1);

  float eyeMask = 0.0;
  vec3 eyeColor = vec3(0.0);
  float eyeBezel = 0.0;
  SocketRes sock = socketDistance(p1, n1);
  if (sock.d < 1.8) {
    float lip = smoothstep(0.95, 0.04, sock.d) * smoothstep(-0.06, 0.18, sock.d);
    float lowerRight = smoothstep(-0.25, 0.85, sock.local.y * 0.80 + sock.local.x * 0.45);
    eyeBezel = lip * lowerRight;
    if (sock.d < 0.35) {
      vec2 curve = clamp(sock.local.xy * 0.90, vec2(-0.96), vec2(0.96));
      vec3 dome = normalize(vec3(curve, sqrt(max(0.04, 1.0 - dot(curve, curve)))));
      vec3 beadN = normalize(u_view * dome);
      vec3 beadRefl = reflect(rdS, beadN);
      float beadSpec = softbox(beadRefl, vec3(-0.52, -0.68, 0.52), vec2(0.22, 0.28), 0.10, -0.35);
      eyeColor = u_ink * 0.12 + vec3(1.0) * (beadSpec * 1.45);
      float aa = max(0.10, u_pixelSize * 1.2);
      eyeMask = 1.0 - smoothstep(-aa * 0.5, aa * 0.5, sock.d);
    }
  }

  vec3 reflDirS = reflect(rdS, n1S);
  vec3 extRefl = sampleOuterStudio(reflDirS, jewelTint);
  vec3 accum = extRefl * f1;

  vec3 rayPos = p1 - n1 * 0.05;
  vec3 rayDir = refract(rd, n1, 1.0 / IOR);
  float weight = 1.0 - f1;
  float directTrans = 0.0;
  float tirEnergy = 0.0;

  if (length(rayDir) < 0.001) {
    rayDir = reflect(rd, n1);
    accum += sampleOuterStudio(u_view * rayDir, jewelTint) * weight;
  } else {
    rayDir = normalize(rayDir);
    vec3 pStart = rayPos + rayDir * 0.05;
    if (mapSdf(pStart) > 0.0) {
      vec3 exitDirS = normalize(u_view * rayDir);
      accum += sampleInternalStudio(p1S, exitDirS, jewelTint, 0.0) * weight;
      directTrans = weight * smoothstep(0.10, -0.70, exitDirS.z);
    } else {
      float s = 0.0;
      float sPrev = 0.0;
      float maxDist = max(u_halfDepth * 4.5, u_radius * 2.4);
      bool exited = false;
      for (int stepIdx = 0; stepIdx < 64; stepIdx++) {
        float d = mapSdf(pStart + rayDir * s);
        if (d > 0.0) { exited = true; break; }
        sPrev = s;
        s += max(-d * 0.82, 0.12);
        if (s > maxDist) break;
      }
      if (exited) {
        float blo = sPrev;
        float bhi = s;
        for (int bStep = 0; bStep < 5; bStep++) {
          float mid = 0.5 * (blo + bhi);
          if (mapSdf(pStart + rayDir * mid) > 0.0) bhi = mid; else blo = mid;
        }
        s = bhi;
      }
      float totalPath = s + 0.06;
      vec3 pExit = pStart + rayDir * s;
      vec3 pExitS = u_view * (pExit - u_pivot);
      float refScale = max(u_halfDepth * 2.2, 14.0);
      float opticalDist = totalPath / (refScale + totalPath * 0.30);
      vec3 beer = exp(-absorbSigma * opticalDist);

      if (!exited) {
        vec3 exitDirS = normalize(u_view * rayDir);
        accum += sampleInternalStudio(pExitS, exitDirS, jewelTint, 0.0) * beer * weight;
        directTrans = weight * smoothstep(0.10, -0.70, exitDirS.z);
      } else {
        vec3 nOut = calcNormalStride(pExit, 1.15);
        vec3 nIn = -nOut;
        vec3 reflDir = normalize(reflect(rayDir, nIn));
        vec3 reflEnv = sampleInternalStudio(pExitS, u_view * reflDir, jewelTint, 1.0);
        vec3 beerTir = exp(-absorbSigma * (opticalDist * 1.22));
        vec3 exitDir = refract(rayDir, nIn, IOR);
        if (length(exitDir) < 0.001) {
          tirEnergy = weight * 0.65;
          accum += reflEnv * beerTir * weight;
        } else {
          exitDir = normalize(exitDir);
          float cosTrans = clamp(dot(exitDir, nOut), 0.0, 1.0);
          float fExit = fresnelSchlick(cosTrans);
          vec3 exitDirS = normalize(u_view * exitDir);
          vec3 envOut = sampleInternalStudio(pExitS, exitDirS, jewelTint, 0.0);
          float exitWeight = weight * (1.0 - fExit);
          float reflWeight = weight * fExit;
          accum += envOut * beer * exitWeight + reflEnv * beerTir * reflWeight;
          directTrans = exitWeight * smoothstep(0.10, -0.70, exitDirS.z);
          tirEnergy = reflWeight * 0.65;
        }
      }
    }
  }

  accum += mix(jewelTint, vec3(1.0), 0.55) * (eyeBezel * 1.05);

  float peak = max(accum.r, max(accum.g, accum.b));
  vec3 col = accum;
  if (peak > 0.0001) {
    float mapped = peak / (1.0 + peak * 0.48);
    col = accum * (mapped / peak);
    float whiteRoll = smoothstep(2.2, 5.2, peak);
    col = mix(col, vec3(mapped), whiteRoll * 0.80);
  }

  float lum = max(col.r, max(col.g, col.b));
  float edgeTransparency = mix(0.36, 0.68, pow(1.0 - cos1, 1.55));
  float alpha = clamp(
    edgeTransparency - 0.12 * clamp(directTrans, 0.0, 1.0)
      + 0.52 * smoothstep(0.16, 0.90, lum)
      + 0.16 * clamp(tirEnergy, 0.0, 1.0),
    0.28,
    0.98
  );

  // Features are enamel on the glass: opaque and softly lit, under the same reflections.
  vec4 paint = surfacePaint(p1);
  if (paint.a > 0.002) {
    float lit = 0.62 + 0.38 * clamp(dot(n1S, normalize(vec3(-0.40, -0.65, 0.65))), 0.0, 1.0);
    vec3 enamel = pow(paint.rgb / paint.a, vec3(2.2)) * lit;
    col = mix(col, enamel + min(extRefl * f1, vec3(0.6)), paint.a);
    alpha = mix(alpha, 1.0, paint.a);
  }

  if (eyeMask > 0.001) {
    float ePeak = max(eyeColor.r, max(eyeColor.g, eyeColor.b));
    vec3 eMapped = ePeak > 0.0001 ? eyeColor * ((ePeak / (1.0 + ePeak * 0.4)) / ePeak) : vec3(0.0);
    col = mix(col, eMapped, eyeMask);
    alpha = mix(alpha, 1.0, eyeMask);
  }

  col = pow(clamp(col, vec3(0.0), vec3(1.0)), vec3(1.0 / 2.2));
  return vec4(col * alpha, alpha);
}

void main() {
  mat3 invView = transpose(u_view);
  vec2 screenXy = vec2(v_ndc.x, -v_ndc.y) * u_radius;

  float maxC = max(u_color.r, max(u_color.g, u_color.b));
  float minC = min(u_color.r, min(u_color.g, u_color.b));
  float sat = maxC > 0.001 ? (maxC - minC) / maxC : 0.0;
  vec3 pureHue = maxC > 0.05 ? u_color / maxC : vec3(0.88, 0.94, 0.97);
  vec3 jewelTint = mix(vec3(0.88, 0.94, 0.97), pureHue, clamp(sat * 1.08, 0.0, 1.0));
  vec3 transColor = mix(vec3(0.97), jewelTint, clamp(sat * 0.88, 0.0, 1.0));
  vec3 absorbSigma = -log(max(transColor, vec3(0.12))) * 0.62 + vec3(0.08);

  vec3 probePos = u_pivot + invView * vec3(screenXy, 0.0);
  float edgeDist = abs(mapSdf(probePos));

  if (u_pixelSize < 0.85 && edgeDist < max(2.2, u_pixelSize * 3.0)) {
    vec2 o1 = vec2(0.375, 0.125) * u_pixelSize;
    vec2 o2 = vec2(-0.125, 0.375) * u_pixelSize;
    vec2 o3 = vec2(-0.375, -0.125) * u_pixelSize;
    vec2 o4 = vec2(0.125, -0.375) * u_pixelSize;
    fragColor = 0.25 * (
      traceRay(screenXy + o1, invView, jewelTint, absorbSigma) +
      traceRay(screenXy + o2, invView, jewelTint, absorbSigma) +
      traceRay(screenXy + o3, invView, jewelTint, absorbSigma) +
      traceRay(screenXy + o4, invView, jewelTint, absorbSigma)
    );
    return;
  }
  fragColor = traceRay(screenXy, invView, jewelTint, absorbSigma);
}
`;

// ============================================================================
// Shared WebGL2 Renderer (one context for all avatars on the page)
// ============================================================================

interface CachedFluffyGeo {
  meshVao: WebGLVertexArrayObject;
  strandVao: WebGLVertexArrayObject;
  vbo: WebGLBuffer;
  ibo: WebGLBuffer;
  rootsVbo: WebGLBuffer;
  coarseStart: number;
  coarseCount: number;
  fineStart: number;
  fineCount: number;
  strandCount: number;
  cx: number;
  cy: number;
  extent: [number, number, number];
  radius: number;
}

interface CachedGlassGeo {
  tex3d: WebGLTexture;
  boxMin: [number, number, number];
  boxSpan: [number, number, number];
  voxelStep: [number, number];
  cx: number;
  cy: number;
  bottomY: number;
  radius: number;
  halfDepth: number;
  twoSided: boolean;
  /** Radius and half stem of a state mark, which is drawn without a baked field; else zeros. */
  capsule: [number, number];
}

export type GpuMaterial = 'fluffy' | 'glass' | 'metal';

/** What the GPU materials need from the WASM module besides an avatar. */
export interface MaterialBindings {
  dyeRampRgba(colorHex: string): Uint8Array;
  buildCapsuleMesh(radius: number, halfHeight: number, cell: number): FluffyMeshDataHandle;
  buildMarkVolume?(d: string, bx: number, by: number, bw: number, bh: number): MarkVolumeDataHandle | undefined;
}

/** A state mark drawn once in its material. */
interface MarkSprite {
  canvas: HTMLCanvasElement;
  dx: number;
  dy: number;
  radius: number;
}

/** Marks are drawn as capsules of this radius: the size the materials' fur and bevels are made for. */
const MARK_RADIUS = 12;
const MAX_MARKS = 32;

export class SharedWebGLRenderer {
  readonly canvas: HTMLCanvasElement;
  readonly gl: WebGL2RenderingContext;

  private fluffyProg: WebGLProgram;
  private glassProg: WebGLProgram;
  private glassVao: WebGLVertexArrayObject;
  private metalProg: WebGLProgram;
  private metalLocs: Record<string, WebGLUniformLocation | null>;
  private pileTex: WebGLTexture;
  private brushedTex: WebGLTexture;
  private eyeTex: WebGLTexture;
  private dyeTex: WebGLTexture;

  private fluffyLocs: Record<string, WebGLUniformLocation | null>;
  private glassLocs: Record<string, WebGLUniformLocation | null>;

  private fluffyCache = new Map<string, CachedFluffyGeo>();
  private glassCache = new Map<string, CachedGlassGeo>();
  private metalCache = new Map<string, CachedGlassGeo>();
  private socketCache = new Map<string, Uint8Array>();
  private uploadedContours: [string, string] = ['', ''];
  private uploadedDye = '';
  private noField: WebGLTexture | null = null;
  private marks = new Map<string, MarkSprite>();
  private paintMaps = new Map<string, WebGLTexture>();
  private paintCanvas: HTMLCanvasElement | null = null;
  private metalEyeRegions = new Float32Array(8);

  static tryCreate(): SharedWebGLRenderer | null {
    if (typeof document === 'undefined') return null;
    const canvas = document.createElement('canvas');
    const gl = canvas.getContext('webgl2', {
      alpha: true,
      antialias: true,
      depth: true,
      premultipliedAlpha: true,
      preserveDrawingBuffer: false,
      powerPreference: 'high-performance',
    });
    if (!gl) return null;
    try {
      return new SharedWebGLRenderer(canvas, gl);
    } catch {
      return null;
    }
  }

  private constructor(canvas: HTMLCanvasElement, gl: WebGL2RenderingContext) {
    this.canvas = canvas;
    this.gl = gl;

    this.fluffyProg = linkProgram(gl, FLUFFY_VS, FLUFFY_FS);
    this.glassProg = linkProgram(gl, GLASS_VS, GLASS_FS);
    this.glassVao = gl.createVertexArray()!;
    this.metalProg = linkProgram(gl, METAL_VS, METAL_FS);
    const uMetal = (name: string) => gl.getUniformLocation(this.metalProg, name);
    this.metalLocs = Object.fromEntries(
      ['view', 'boxMin', 'boxSpan', 'voxelStep', 'pivot', 'radius', 'pixelSize', 'isCapsule', 'capsuleDims', 'color', 'ink', 'eyeRegion[0]', 'eyeSize[0]', 'volumeField', 'eyeField', 'paintMap', 'paintLod', 'twoSided'].map((n) => [n, uMetal(n)]),
    );

    const uFluffy = (name: string) => gl.getUniformLocation(this.fluffyProg, name);
    this.fluffyLocs = {
      u_view: uFluffy('u_view'),
      u_pivot: uFluffy('u_pivot'),
      u_radius: uFluffy('u_radius'),
      u_extent: uFluffy('u_extent'),
      u_shell: uFluffy('u_shell'),
      u_strandWidth: uFluffy('u_strandWidth'),
      u_pass: uFluffy('u_pass'),
      u_fewerReads: uFluffy('u_fewerReads'),
      u_finish: uFluffy('u_finish'),
      u_color: uFluffy('u_color'),
      u_ink: uFluffy('u_ink'),
      u_eyeRegion0: uFluffy('u_eyeRegion0'),
      u_eyeRegion1: uFluffy('u_eyeRegion1'),
      u_eyeSize: uFluffy('u_eyeSize'),
      u_pileTex: uFluffy('u_pileTex'),
      u_eyeField: uFluffy('u_eyeField'),
      u_brushedPile: uFluffy('u_brushedPile'),
      u_dyeRamp: uFluffy('u_dyeRamp'),
      u_paintMap: uFluffy('u_paintMap'),
      u_paintLod: uFluffy('u_paintLod'),
      u_mouth: uFluffy('u_mouth'),
      u_mouthOpen: uFluffy('u_mouthOpen'),
    };

    const uGlass = (name: string) => gl.getUniformLocation(this.glassProg, name);
    this.glassLocs = {
      u_view: uGlass('u_view'),
      u_boxMin: uGlass('u_boxMin'),
      u_radius: uGlass('u_radius'),
      u_boxSpan: uGlass('u_boxSpan'),
      u_halfDepth: uGlass('u_halfDepth'),
      u_pivot: uGlass('u_pivot'),
      u_bottomY: uGlass('u_bottomY'),
      u_voxelStep: uGlass('u_voxelStep'),
      u_pixelSize: uGlass('u_pixelSize'),
      u_color: uGlass('u_color'),
      u_ink: uGlass('u_ink'),
      u_eyeRegion0: uGlass('u_eyeRegion0'),
      u_eyeRegion1: uGlass('u_eyeRegion1'),
      u_eyeSize: uGlass('u_eyeSize'),
      u_volumeField: uGlass('u_volumeField'),
      u_eyeField: uGlass('u_eyeField'),
      u_paintMap: uGlass('u_paintMap'),
      u_paintLod: uGlass('u_paintLod'),
      u_twoSided: uGlass('u_twoSided'),
      u_capsule: uGlass('u_capsule'),
    };

    // 128x128 fiber tile with GPU mipmaps
    this.pileTex = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, this.pileTex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, buildFiberTileCanvas());
    gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.REPEAT);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);

    // 64x64x64 3D brushed pile with GPU mipmaps
    this.brushedTex = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_3D, this.brushedTex);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    gl.texImage3D(gl.TEXTURE_3D, 0, gl.R8, 64, 64, 64, 0, gl.RED, gl.UNSIGNED_BYTE, buildRootVolume(64));
    gl.generateMipmap(gl.TEXTURE_3D);
    gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_WRAP_S, gl.REPEAT);
    gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_WRAP_T, gl.REPEAT);
    gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_WRAP_R, gl.REPEAT);
    gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);

    // 192x96 R8 eye socket SDF texture (2 slots side by side)
    this.eyeTex = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, this.eyeTex);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    gl.texImage2D(
      gl.TEXTURE_2D,
      0,
      gl.R8,
      2 * SOCKET_TILE,
      SOCKET_TILE,
      0,
      gl.RED,
      gl.UNSIGNED_BYTE,
      new Uint8Array(2 * SOCKET_TILE * SOCKET_TILE).fill(255),
    );
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);

    // 96x1 RGBA OKLCH dye ramp texture
    this.dyeTex = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, this.dyeTex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 96, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(96 * 4));
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
  }

  /** Bind a frame's features and mouth to a texture unit; the mip level to read, or -1 without any. */
  private bindPaint(
    source: WasmMaterialSource,
    frame: MaterialFramePayload,
    unit: number,
    sampler: WebGLUniformLocation | null,
    unitsPerPixel: number,
  ): number {
    const gl = this.gl;
    // Always its own unit: samplers of different types may not share one, even unused.
    gl.uniform1i(sampler, unit);
    gl.activeTexture(gl.TEXTURE0 + unit);
    if (!frame.paintKey) {
      gl.bindTexture(gl.TEXTURE_2D, this.dyeTex);
      return -1;
    }
    let tex = this.paintMaps.get(frame.paintKey);
    if (tex) {
      // Keep the most recently used maps.
      this.paintMaps.delete(frame.paintKey);
      gl.bindTexture(gl.TEXTURE_2D, tex);
    } else {
      if (this.paintMaps.size >= MAX_PAINT_MAPS) {
        const [oldest, stale] = this.paintMaps.entries().next().value!;
        gl.deleteTexture(stale);
        this.paintMaps.delete(oldest);
      }
      tex = gl.createTexture()!;
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, this.drawPaint(source.paintLayersJson()));
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
      gl.generateMipmap(gl.TEXTURE_2D);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    }
    this.paintMaps.set(frame.paintKey, tex);
    return Math.max(0, Math.log2((unitsPerPixel * PAINT_SIZE) / 100));
  }

  private drawPaint(layersJson: string): HTMLCanvasElement {
    const canvas = (this.paintCanvas ??= document.createElement('canvas'));
    canvas.width = 2 * PAINT_SIZE; // Also clears it.
    canvas.height = PAINT_SIZE;
    const ctx = canvas.getContext('2d')!;
    const scale = PAINT_SIZE / 100;
    for (const [side, fill, d] of JSON.parse(layersJson) as [number, string, string][]) {
      ctx.setTransform(scale, 0, 0, scale, side * PAINT_SIZE, 0);
      ctx.fillStyle = fill;
      ctx.fill(new Path2D(d));
    }
    return canvas;
  }

  private uploadEyes(eyes: MaterialEyeInfo[]): {
    r0: [number, number, number, number];
    r1: [number, number, number, number];
    sizes: [number, number, number, number];
  } {
    const gl = this.gl;
    const regions: [[number, number, number, number], [number, number, number, number]] = [
      [0, 0, 0, 0],
      [0, 0, 0, 0],
    ];
    const sizes: [number, number, number, number] = [0, 0, 0, 0];

    gl.bindTexture(gl.TEXTURE_2D, this.eyeTex);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);

    for (let slot = 0; slot < Math.min(2, eyes.length); slot++) {
      const eye = eyes[slot];
      regions[slot] = [eye.cx + eye.dx, eye.cy + eye.dy, eye.span, eye.ez + SOCKET_RISE];
      sizes[slot * 2] = eye.w;
      sizes[slot * 2 + 1] = eye.h * exposedHeight(eye.w, eye.h);

      if (this.uploadedContours[slot] !== eye.key) {
        let tile = this.socketCache.get(eye.key);
        if (!tile) {
          if (this.socketCache.size > 128) this.socketCache.clear();
          tile = buildSocketTile(eye);
          this.socketCache.set(eye.key, tile);
        }
        gl.texSubImage2D(
          gl.TEXTURE_2D,
          0,
          slot * SOCKET_TILE,
          0,
          SOCKET_TILE,
          SOCKET_TILE,
          gl.RED,
          gl.UNSIGNED_BYTE,
          tile,
        );
        this.uploadedContours[slot] = eye.key;
      }
    }
    return { r0: regions[0], r1: regions[1], sizes };
  }

  private ensureFluffyGeo(source: WasmMaterialSource, shapeKey: string, cell: number): CachedFluffyGeo {
    const key = `${shapeKey}|${Math.round(cell * 100)}`;
    const existing = this.fluffyCache.get(key);
    if (existing) return existing;

    const gl = this.gl;
    const data = source.buildFluffyMesh(cell);
    const verts = data.vertices;
    const indices = data.indices;
    const roots = data.roots;

    const vbo = gl.createBuffer()!;
    gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
    gl.bufferData(gl.ARRAY_BUFFER, verts, gl.STATIC_DRAW);

    const ibo = gl.createBuffer()!;
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ibo);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, indices, gl.STATIC_DRAW);

    const meshVao = gl.createVertexArray()!;
    gl.bindVertexArray(meshVao);
    gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ibo);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 24, 0);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 24, 12);
    gl.disableVertexAttribArray(2);
    gl.vertexAttrib2f(2, 0.5, 0.5);

    const rootsVbo = gl.createBuffer()!;
    gl.bindBuffer(gl.ARRAY_BUFFER, rootsVbo);
    gl.bufferData(gl.ARRAY_BUFFER, roots, gl.STATIC_DRAW);

    const strandVao = gl.createVertexArray()!;
    gl.bindVertexArray(strandVao);
    gl.bindBuffer(gl.ARRAY_BUFFER, rootsVbo);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 32, 0);
    gl.vertexAttribDivisor(0, 1);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 32, 12);
    gl.vertexAttribDivisor(1, 1);
    gl.enableVertexAttribArray(2);
    gl.vertexAttribPointer(2, 2, gl.FLOAT, false, 32, 24);
    gl.vertexAttribDivisor(2, 1);
    gl.bindVertexArray(null);

    const geo: CachedFluffyGeo = {
      meshVao,
      strandVao,
      vbo,
      ibo,
      rootsVbo,
      coarseStart: data.coarseStart,
      coarseCount: data.coarseCount,
      fineStart: data.fineStart,
      fineCount: data.fineCount,
      strandCount: roots.length / 8,
      cx: data.cx,
      cy: data.cy,
      extent: [data.rx, data.ry, data.rz],
      radius: data.radius,
    };
    data.free();
    this.fluffyCache.set(key, geo);
    return geo;
  }

  /** A capsule's distance is computed in the shader, so there is nothing to bake. */
  private capsuleGeo({ radius: r, halfHeight }: { radius: number; halfHeight: number }): CachedGlassGeo {
    if (!this.noField) {
      const gl = this.gl;
      this.noField = gl.createTexture()!;
      gl.bindTexture(gl.TEXTURE_3D, this.noField);
      gl.texImage3D(gl.TEXTURE_3D, 0, gl.R16F, 1, 1, 1, 0, gl.RED, gl.HALF_FLOAT, new Uint16Array(1));
      gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    }
    return {
      tex3d: this.noField,
      boxMin: [0, 0, 0],
      boxSpan: [1, 1, 1],
      voxelStep: [1, 1],
      cx: 0,
      cy: 0,
      bottomY: halfHeight,
      radius: Math.ceil(Math.hypot(r, halfHeight, r) + 4),
      halfDepth: r,
      twoSided: false,
      capsule: [r, Math.max(0, halfHeight - r)],
    };
  }

  /** Draw an avatar, or the capsule a frame asks for, in one of the GPU materials. */
  render(
    material: GpuMaterial,
    source: WasmMaterialSource,
    wasm: MaterialBindings,
    frame: MaterialFramePayload,
    scale: number,
  ): { cx: number; cy: number; radius: number; pixels: number } {
    if (material === 'metal') return this.renderMetal(source, frame, scale);
    if (material === 'glass') return this.renderGlass(source, frame, scale);
    return this.renderFluffy(source, wasm.dyeRampRgba, frame, scale, material);
  }

  /** A dot or bar in the avatar's material. Marks face front, so one drawing serves every frame. */
  private markSprite(
    material: GpuMaterial,
    source: WasmMaterialSource,
    wasm: MaterialBindings,
    body: MaterialFramePayload,
    [w, h]: [number, number],
    scale: number,
  ): MarkSprite {
    const aspect = Math.round((1000 * h) / w) / 1000;
    const unit = w / (2 * MARK_RADIUS);
    // Powers of two, with headroom for the hop's stretch: a resize doesn't redraw at every step.
    const density = Math.min(8, Math.max(0.5, 2 ** Math.ceil(Math.log2(1.12 * scale * unit))));
    const key = `${material}|${body.color}|${aspect}|${density}`;
    const hit = this.marks.get(key);
    if (hit) return hit;

    const capsule = { radius: MARK_RADIUS, halfHeight: MARK_RADIUS * aspect };
    const coat = this.render(
      material,
      // Glass and metal bake nothing for a capsule; only the mesh is asked for.
      {
        buildFluffyMesh: (cell) => wasm.buildCapsuleMesh(capsule.radius, capsule.halfHeight, cell),
        bakeGlassSdf: (hiRes) => source.bakeGlassSdf(hiRes),
        bakeMetalSdf: (hiRes) => source.bakeMetalSdf(hiRes),
        paintLayersJson: () => '[]',
      },
      wasm,
      {
        ...body,
        shapeKey: `capsule|${aspect}`,
        ink: body.color,
        inkRgb: body.colorRgb,
        view: [1, 0, 0, 0, 1, 0, 0, 0, 1],
        eyes: [],
        paintKey: undefined,
        mouth: undefined,
        capsule,
      },
      density,
    );
    const canvas = document.createElement('canvas');
    canvas.width = coat.pixels;
    canvas.height = coat.pixels;
    canvas.getContext('2d')?.drawImage(this.canvas, 0, 0);
    if (this.marks.size >= MAX_MARKS) this.marks.clear();
    const sprite = { canvas, dx: 0, dy: 0, radius: coat.radius / (2 * MARK_RADIUS) };
    this.marks.set(key, sprite);
    return sprite;
  }

  private outlineMarkSprite(
    material: GpuMaterial,
    wasm: MaterialBindings,
    body: MaterialFramePayload,
    d: string,
    box: [number, number, number, number],
    scale: number,
  ): MarkSprite | null {
    if (!wasm.buildMarkVolume) return null;
    const [bx, by, bw, bh] = box;
    const densityBucket = Math.min(8, Math.max(0.5, 2 ** Math.ceil(Math.log2(1.12 * scale))));
    const key = `outline|${material}|${body.color}|${d}|${densityBucket}`;
    const hit = this.marks.get(key);
    if (hit) return hit;

    const vol = wasm.buildMarkVolume(d, bx, by, bw, bh);
    if (!vol) return null;
    try {
      const mScale = vol.scale;
      const density = Math.min(8, Math.max(0.5, 2 ** Math.ceil(Math.log2((1.12 * scale) / mScale))));
      const coat = this.render(
        material,
        vol,
        wasm,
        {
          ...body,
          shapeKey: vol.key,
          ink: body.color,
          inkRgb: body.colorRgb,
          view: [1, 0, 0, 0, 1, 0, 0, 0, 1],
          eyes: [],
          paintKey: undefined,
          mouth: undefined,
          capsule: undefined,
        },
        density,
      );
      const canvas = document.createElement('canvas');
      canvas.width = coat.pixels;
      canvas.height = coat.pixels;
      canvas.getContext('2d')?.drawImage(this.canvas, 0, 0);
      if (this.marks.size >= MAX_MARKS) this.marks.clear();
      const r = coat.radius / mScale;
      const dx = vol.cx + (coat.cx - 50) / mScale - r;
      const dy = vol.cy + (coat.cy - 50) / mScale - r;
      const sprite: MarkSprite = { canvas, dx, dy, radius: r };
      this.marks.set(key, sprite);
      return sprite;
    } finally {
      vol.free();
    }
  }

  /** Paint a mark under the context's transform in the active 3D GPU material. */
  paintMark(
    ctx: CanvasRenderingContext2D,
    mark: Extract<OverlayShapeJson, { kind: 'mark' }>,
    material: GpuMaterial,
    source: WasmMaterialSource,
    wasm: MaterialBindings,
    body: MaterialFramePayload,
    scale: number,
  ): boolean {
    const tinted = mark.fill ? { ...body, color: mark.fill, colorRgb: parseHexRgb(mark.fill, body.colorRgb) } : body;
    if (mark.capsule) {
      const sprite = this.markSprite(material, source, wasm, tinted, mark.capsule, scale);
      const r = sprite.radius * mark.capsule[0];
      ctx.drawImage(sprite.canvas, -r, -r, 2 * r, 2 * r);
      return true;
    }
    if (mark.box) {
      const sprite = this.outlineMarkSprite(material, wasm, tinted, mark.d, mark.box, scale);
      if (!sprite) return false;
      ctx.drawImage(sprite.canvas, sprite.dx, sprite.dy, 2 * sprite.radius, 2 * sprite.radius);
      return true;
    }
    return false;
  }

  private ensureGlassGeo(source: WasmMaterialSource, shapeKey: string, hiRes: boolean, metal = false): CachedGlassGeo {
    const key = `${shapeKey}|${hiRes ? 'hi' : 'lo'}`;
    const cache = metal ? this.metalCache : this.glassCache;
    const existing = cache.get(key);
    if (existing) return existing;

    const gl = this.gl;
    const data = metal ? source.bakeMetalSdf(hiRes) : source.bakeGlassSdf(hiRes);
    const tex3d = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_3D, tex3d);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 2);
    gl.texImage3D(
      gl.TEXTURE_3D,
      0,
      gl.R16F,
      data.nxy,
      data.nxy,
      data.nz,
      0,
      gl.RED,
      gl.HALF_FLOAT,
      data.dataF16,
    );
    gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_WRAP_R, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);

    const bMin = data.boxMin;
    const bSpan = data.boxSpan;
    const vStep = data.voxelStep;
    const geo: CachedGlassGeo = {
      tex3d,
      boxMin: [bMin[0], bMin[1], bMin[2]],
      boxSpan: [bSpan[0], bSpan[1], bSpan[2]],
      voxelStep: [vStep[0], vStep[1]],
      cx: data.cx,
      cy: data.cy,
      bottomY: data.bottomY,
      radius: data.radius,
      halfDepth: data.halfDepth,
      twoSided: data.twoSided,
      capsule: [0, 0],
    };
    data.free();
    cache.set(key, geo);
    return geo;
  }

  private renderFluffy(
    source: WasmMaterialSource,
    dyeRampFn: (hex: string) => Uint8Array,
    frame: MaterialFramePayload,
    scale: number,
    finish: 'fluffy' | 'matte' = 'fluffy',
  ): { cx: number; cy: number; radius: number; pixels: number } {
    const gl = this.gl;
    const detail = fluffyDetail(scale);
    const geo = this.ensureFluffyGeo(source, frame.shapeKey, detail.cell);
    const pixels = Math.max(MIN_PIXELS, Math.min(MAX_PIXELS, Math.ceil(2 * geo.radius * scale)));
    if (this.canvas.width !== pixels || this.canvas.height !== pixels) {
      this.canvas.width = pixels;
      this.canvas.height = pixels;
    }

    const { r0, r1, sizes } = this.uploadEyes(frame.eyes);
    if (this.uploadedDye !== frame.color) {
      const ramp = dyeRampFn(frame.color);
      gl.bindTexture(gl.TEXTURE_2D, this.dyeTex);
      gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 96, 1, gl.RGBA, gl.UNSIGNED_BYTE, ramp);
      this.uploadedDye = frame.color;
    }

    gl.viewport(0, 0, pixels, pixels);
    gl.disable(gl.BLEND);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LESS);
    gl.depthMask(true);
    gl.clearColor(0, 0, 0, 0);
    gl.clearDepth(1.0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);

    gl.useProgram(this.fluffyProg);
    const L = this.fluffyLocs;
    gl.uniformMatrix3fv(L.u_view, false, frame.view);
    gl.uniform3f(L.u_pivot, geo.cx, geo.cy, 0);
    gl.uniform1f(L.u_radius, geo.radius);
    gl.uniform3f(L.u_extent, geo.extent[0], geo.extent[1], geo.extent[2]);
    gl.uniform1f(L.u_strandWidth, ROOT_PASSES / detail.strandPasses);
    gl.uniform1i(L.u_fewerReads, detail.fewerReads ? 1 : 0);
    gl.uniform1i(L.u_finish, finish === 'matte' ? 1 : 0);
    gl.uniform3f(L.u_color, frame.colorRgb[0], frame.colorRgb[1], frame.colorRgb[2]);
    gl.uniform3f(L.u_ink, frame.inkRgb[0], frame.inkRgb[1], frame.inkRgb[2]);
    gl.uniform4fv(L.u_eyeRegion0, r0);
    gl.uniform4fv(L.u_eyeRegion1, r1);
    gl.uniform4fv(L.u_eyeSize, sizes);

    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.pileTex);
    gl.uniform1i(L.u_pileTex, 0);

    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, this.eyeTex);
    gl.uniform1i(L.u_eyeField, 1);

    gl.activeTexture(gl.TEXTURE2);
    gl.bindTexture(gl.TEXTURE_3D, this.brushedTex);
    gl.uniform1i(L.u_brushedPile, 2);

    gl.activeTexture(gl.TEXTURE3);
    gl.bindTexture(gl.TEXTURE_2D, this.dyeTex);
    gl.uniform1i(L.u_dyeRamp, 3);

    gl.uniform1f(L.u_paintLod, this.bindPaint(source, frame, 4, L.u_paintMap, (2 * geo.radius) / pixels));
    const [mx, my, half, sag, open, lip] = frame.mouth ?? [0, 0, 0, 0, 0, 0];
    gl.uniform4f(L.u_mouth, mx, my, half, sag);
    gl.uniform2f(L.u_mouthOpen, open, lip);

    // 1. Body pass
    gl.bindVertexArray(geo.meshVao);
    gl.uniform1i(L.u_pass, 0);
    gl.uniform1f(L.u_shell, 0);
    const bodyStart = detail.fineSockets ? geo.fineStart : geo.coarseStart;
    const bodyCount = detail.fineSockets ? geo.fineCount : geo.coarseCount;
    gl.drawElements(gl.TRIANGLES, bodyCount, gl.UNSIGNED_INT, bodyStart * 4);

    // Matte is the bare body: no shells, no strands.
    if (finish === 'matte') {
      gl.bindVertexArray(null);
      return { cx: geo.cx, cy: geo.cy, radius: geo.radius, pixels };
    }

    // 2. Shell passes
    gl.uniform1i(L.u_pass, 1);
    for (let layer = 1; layer <= detail.drawnShells; layer++) {
      gl.uniform1f(L.u_shell, layer / detail.shells);
      gl.drawElements(gl.TRIANGLES, geo.coarseCount, gl.UNSIGNED_INT, geo.coarseStart * 4);
    }

    // 3. Instanced strand pass (triangle strip of 8 verts per strand)
    const instances = rootsIn(geo.strandCount, detail.strandPasses);
    if (instances > 0) {
      gl.bindVertexArray(geo.strandVao);
      gl.uniform1i(L.u_pass, 2);
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 8, instances);
    }
    gl.bindVertexArray(null);

    return { cx: geo.cx, cy: geo.cy, radius: geo.radius, pixels };
  }

  private renderGlass(
    source: WasmMaterialSource,
    frame: MaterialFramePayload,
    scale: number,
  ): { cx: number; cy: number; radius: number; pixels: number } {
    const gl = this.gl;
    const geo = frame.capsule ? this.capsuleGeo(frame.capsule) : this.ensureGlassGeo(source, frame.shapeKey, scale >= 1.4);
    const pixels = Math.max(MIN_PIXELS, Math.min(MAX_PIXELS, Math.ceil(2 * geo.radius * scale)));
    if (this.canvas.width !== pixels || this.canvas.height !== pixels) {
      this.canvas.width = pixels;
      this.canvas.height = pixels;
    }

    const { r0, r1, sizes } = this.uploadEyes(frame.eyes);

    gl.viewport(0, 0, pixels, pixels);
    gl.disable(gl.BLEND);
    gl.disable(gl.DEPTH_TEST);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);

    gl.useProgram(this.glassProg);
    const L = this.glassLocs;
    gl.uniformMatrix3fv(L.u_view, false, frame.view);
    gl.uniform3fv(L.u_boxMin, geo.boxMin);
    gl.uniform1f(L.u_radius, geo.radius);
    gl.uniform3fv(L.u_boxSpan, geo.boxSpan);
    gl.uniform1f(L.u_halfDepth, geo.halfDepth);
    gl.uniform3f(L.u_pivot, geo.cx, geo.cy, 0);
    gl.uniform1f(L.u_bottomY, geo.bottomY);
    gl.uniform2fv(L.u_voxelStep, geo.voxelStep);
    gl.uniform1f(L.u_pixelSize, (2 * geo.radius) / pixels);
    gl.uniform3f(L.u_color, frame.colorRgb[0], frame.colorRgb[1], frame.colorRgb[2]);
    gl.uniform3f(L.u_ink, frame.inkRgb[0], frame.inkRgb[1], frame.inkRgb[2]);
    gl.uniform4fv(L.u_eyeRegion0, r0);
    gl.uniform4fv(L.u_eyeRegion1, r1);
    gl.uniform4fv(L.u_eyeSize, sizes);

    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_3D, geo.tex3d);
    gl.uniform1i(L.u_volumeField, 0);

    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, this.eyeTex);
    gl.uniform1i(L.u_eyeField, 1);

    gl.uniform1i(L.u_twoSided, geo.twoSided ? 1 : 0);
    gl.uniform2fv(L.u_capsule, geo.capsule);
    gl.uniform1f(L.u_paintLod, this.bindPaint(source, frame, 2, L.u_paintMap, (2 * geo.radius) / pixels));

    gl.bindVertexArray(this.glassVao);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.bindVertexArray(null);

    return { cx: geo.cx, cy: geo.cy, radius: geo.radius, pixels };
  }

  private renderMetal(
    source: WasmMaterialSource,
    frame: MaterialFramePayload,
    scale: number,
  ): { cx: number; cy: number; radius: number; pixels: number } {
    const gl = this.gl;
    const geo = frame.capsule ? this.capsuleGeo(frame.capsule) : this.ensureGlassGeo(source, frame.shapeKey, scale >= 1.4, true);
    const pixels = Math.max(MIN_PIXELS, Math.min(MAX_PIXELS, Math.ceil(2 * geo.radius * scale)));
    if (this.canvas.width !== pixels || this.canvas.height !== pixels) {
      this.canvas.width = pixels;
      this.canvas.height = pixels;
    }

    const { r0, r1, sizes } = this.uploadEyes(frame.eyes);

    gl.viewport(0, 0, pixels, pixels);
    gl.disable(gl.BLEND);
    gl.disable(gl.DEPTH_TEST);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);

    gl.useProgram(this.metalProg);
    const L = this.metalLocs;
    gl.uniformMatrix3fv(L.view, false, frame.view);
    gl.uniform3fv(L.boxMin, geo.boxMin);
    gl.uniform3fv(L.boxSpan, geo.boxSpan);
    gl.uniform2fv(L.voxelStep, geo.voxelStep);
    gl.uniform3f(L.pivot, geo.cx, geo.cy, 0);
    gl.uniform1f(L.radius, geo.radius);
    gl.uniform1f(L.pixelSize, (2 * geo.radius) / pixels);
    gl.uniform1i(L.isCapsule, geo.capsule[0] > 0 ? 1 : 0);
    gl.uniform2fv(L.capsuleDims, geo.capsule);
    gl.uniform3f(L.color, frame.colorRgb[0], frame.colorRgb[1], frame.colorRgb[2]);
    gl.uniform3f(L.ink, frame.inkRgb[0], frame.inkRgb[1], frame.inkRgb[2]);
    const regions = this.metalEyeRegions;
    regions.set(r0, 0);
    regions.set(r1, 4);
    gl.uniform4fv(L['eyeRegion[0]'], regions);
    gl.uniform2fv(L['eyeSize[0]'], sizes);

    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_3D, geo.tex3d);
    gl.uniform1i(L.volumeField, 0);
    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, this.eyeTex);
    gl.uniform1i(L.eyeField, 1);
    gl.uniform1i(L.twoSided, geo.twoSided ? 1 : 0);
    gl.uniform1f(L.paintLod, this.bindPaint(source, frame, 2, L.paintMap, (2 * geo.radius) / pixels));

    gl.bindVertexArray(this.glassVao);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.bindVertexArray(null);

    return { cx: geo.cx, cy: geo.cy, radius: geo.radius, pixels };
  }
}

const overlayPaths = new Map<string, Path2D>();

function overlayPath(d: string): Path2D {
  let path = overlayPaths.get(d);
  if (!path) {
    if (overlayPaths.size >= 256) overlayPaths.clear();
    path = new Path2D(d);
    overlayPaths.set(d, path);
  }
  return path;
}

function parseHexRgb(hex: string, fallback: [number, number, number]): [number, number, number] {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex);
  if (!m) return fallback;
  const n = parseInt(m[1], 16);
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
}

function paintOverlays(
  ctx: CanvasRenderingContext2D,
  shapes: OverlayShapeJson[],
  color: string,
  scale: number,
  off: number,
  paintMark: (mark: Extract<OverlayShapeJson, { kind: 'mark' }>) => boolean,
): void {
  for (const s of shapes) {
    const m = s.matrix;
    ctx.setTransform(scale * m[0], scale * m[1], scale * m[2], scale * m[3], scale * m[4] + off, scale * m[5] + off);
    if (s.kind === 'mark') {
      if (paintMark(s)) continue;
      ctx.fillStyle = s.fill ?? color;
      ctx.fill(overlayPath(s.d), s.evenOdd ? 'evenodd' : 'nonzero');
    } else {
      const g = ctx.createLinearGradient(s.x1, s.y1, s.x2, s.y2);
      const n = s.stops.length;
      for (let i = 0; i < n; i++) {
        g.addColorStop(n > 1 ? i / (n - 1) : 0, s.stops[i]);
      }
      ctx.fillStyle = g;
      if (s.points.length > 0) {
        ctx.beginPath();
        ctx.moveTo(s.points[0][0], s.points[0][1]);
        for (let i = 1; i < s.points.length; i++) {
          ctx.lineTo(s.points[i][0], s.points[i][1]);
        }
        ctx.closePath();
        ctx.fill();
      } else {
        ctx.fill(overlayPath(s.d));
      }
    }
  }
}

/** Draw a frame in a GPU material: the body, and whatever goes behind and in front of it. */
export function paintMaterialFrame(
  glRenderer: SharedWebGLRenderer,
  targetCanvas: HTMLCanvasElement,
  material: GpuMaterial,
  source: WasmMaterialSource,
  wasm: MaterialBindings,
  frame: MaterialFramePayload,
  pixels: number,
  bleed = 0,
): void {
  if (targetCanvas.width !== pixels || targetCanvas.height !== pixels) {
    targetCanvas.width = pixels;
    targetCanvas.height = pixels;
  }
  const ctx = targetCanvas.getContext('2d');
  if (!ctx) return;

  const span = 100 + 2 * bleed;
  const scale = pixels / span;
  const off = bleed * scale;
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, pixels, pixels);
  const overlays = (shapes: OverlayShapeJson[]) =>
    paintOverlays(ctx, shapes, frame.color, scale, off, (mark) =>
      glRenderer.paintMark(ctx, mark, material, source, wasm, frame, scale),
    );

  // 1. Back ribbons / marks
  overlays(frame.backShapes);

  // 2. 3D material body under frame.root transform. Marks share its canvas, so it is drawn right
  // before it is copied, and not at all while a mark has taken its place.
  if (frame.surfaceScale > 0.001) {
    const coat = glRenderer.render(material, source, wasm, frame, scale);
    const r = frame.root;
    ctx.setTransform(scale * r[0], scale * r[1], scale * r[2], scale * r[3], scale * r[4] + off, scale * r[5] + off);
    const radius = coat.radius * frame.surfaceScale;
    ctx.drawImage(glRenderer.canvas, coat.cx - radius, coat.cy - radius, 2 * radius, 2 * radius);
  }

  // 3. Front ribbons / marks
  overlays(frame.frontShapes);
}
