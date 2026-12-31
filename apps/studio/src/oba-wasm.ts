/**
 * Drop-in `open-bot-avatar` + `open-bot-avatar/dom` + materials adapter
 * backed 100% by the clean-room Rust/WASM engine (`bot-mascot-wasm`).
 */
import initWasmModule, * as wasm from '@orbiq-one/bot-mascot-wasm';
import {
  avatarSilhouette as wasmAvatarSilhouette,
  mountAvatar as mountWasmAvatar,
  fluffy,
  glass,
  metal,
  type AvatarDefinition,
  type AvatarDetail,
  type AvatarMaterial,
  type AvatarMood,
  type AvatarOptions,
  type AvatarSilhouette,
  type AvatarState,
  type MountedAvatar,
} from '@orbiq-one/bot-mascot-wasm/mount';

export { fluffy, glass, metal };
export type { AvatarDefinition, AvatarDetail, AvatarMaterial, AvatarMood, AvatarOptions, AvatarSilhouette, AvatarState, MountedAvatar };

export const DEFAULT_COLOR = '#ff6a1a';
export const DEFAULT_EYE_COLOR = '#151515';
export const DEFAULT_DEPTH = 6;

export const STATES: readonly AvatarState[] = [
  'idle',
  'listening',
  'thinking',
  'working',
  'speaking',
  'waiting',
  'question',
  'blocked',
  'error',
  'sleeping',
  'done',
];
export const MOODS: readonly AvatarMood[] = ['neutral', 'happy', 'excited', 'curious', 'surprised'];

export type ValidationResult =
  | { ok: true; value: AvatarDefinition }
  | { ok: false; errors: string[] };

export interface RenderOptions {
  color?: string;
  eyeColor?: string;
  size?: number;
  depth?: number;
  view?: { yaw: number; pitch: number };
  time?: number;
  gaze?: { x: number; y: number; weight?: number };
  state?: AvatarState;
  mood?: AvatarMood;
  motion?: 'idle' | 'thinking' | 'happy';
  stateAge?: number;
  reducedMotion?: boolean;
  detail?: AvatarDetail;
}

export let examples: AvatarDefinition[] = [];

let initialized = false;

/** Initialize the Rust WASM module once before rendering the app. */
export async function initObaWasm(): Promise<void> {
  if (initialized) return;
  await initWasmModule();
  examples = JSON.parse(wasm.examplesJson()) as AvatarDefinition[];
  initialized = true;
}

export function getExample(id: string): AvatarDefinition | undefined {
  const json = wasm.getExampleJson(id);
  return json ? (JSON.parse(json) as AvatarDefinition) : undefined;
}

export function validateAvatar(input: unknown): ValidationResult {
  try {
    return JSON.parse(wasm.validateAvatarJson(JSON.stringify(input))) as ValidationResult;
  } catch (e) {
    return { ok: false, errors: [e instanceof Error ? e.message : String(e)] };
  }
}

export function renderAvatarSvg(definition: AvatarDefinition, options: RenderOptions = {}): string {
  return wasm.renderAvatarSvg(JSON.stringify(definition), JSON.stringify(options));
}

/** The body merged into one outline, and the resting eyes. Throws if the definition is invalid. */
export function avatarSilhouette(definition: AvatarDefinition): AvatarSilhouette {
  return wasmAvatarSilhouette(wasm, definition);
}

export function isState(value: unknown): value is AvatarState {
  return typeof value === 'string' && (STATES as readonly string[]).includes(value);
}

export function isMood(value: unknown): value is AvatarMood {
  return typeof value === 'string' && (MOODS as readonly string[]).includes(value);
}

export function resolveLook(given: {
  state?: unknown;
  mood?: unknown;
  motion?: unknown;
}): { state: AvatarState; mood: AvatarMood } {
  return {
    state: isState(given.state) ? given.state : given.motion === 'thinking' ? 'thinking' : 'idle',
    mood: isMood(given.mood) ? given.mood : given.motion === 'happy' ? 'happy' : 'neutral',
  };
}

export function mountAvatar(element: HTMLElement, options: AvatarOptions): MountedAvatar {
  return mountWasmAvatar(wasm, element, options);
}
