import { avatarSilhouette, type AvatarDefinition } from "open-bot-avatar";

/** Line width in viewBox units, and the room around the 100-unit box that keeps it from being clipped. */
const LINE = 4;
const MARGIN = 4;
/** The mouth's line, a little lighter than the body's. */
const MOUTH_LINE = 3;
/** The largest raised feature that still reads as a nose or beak; a muzzle is wider. */
const NOSE_MAX = 24;

const num = (n: number) => String(Math.round(n * 100) / 100);

/** The longer side of a path's bounds, sampled along it so that the path needs no layout. */
function extent(d: string): number {
  const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
  path.setAttribute("d", d);
  const length = path.getTotalLength();
  const points = Array.from({ length: 65 }, (_, i) => path.getPointAtLength((length * i) / 64));
  const span = (values: number[]) => Math.max(...values) - Math.min(...values);
  return Math.max(span(points.map((p) => p.x)), span(points.map((p) => p.y)));
}

/** The features that make up the face: a nose or beak, by name or as a small raised shape. */
function noses(definition: AvatarDefinition) {
  return (definition.features ?? []).filter(
    (f) => /(^|-)(nose|beak|snout)(-|$)/.test(f.id) || ((f.raise ?? 0) > 0 && extent(f.path) <= NOSE_MAX),
  );
}

/** Whether the avatar has a nose or mouth to draw. */
export function hasFace(definition: AvatarDefinition): boolean {
  return definition.mouth !== undefined || noses(definition).length > 0;
}

/**
 * The avatar as a line icon: its body merged into one outline, with or without its resting eyes and
 * its nose and mouth. Other features, such as patches and inner ears, are left out.
 * Painted in currentColor, so it takes the text color where it is inlined and is black as a file.
 * Throws if the definition is invalid.
 */
export function silhouetteSvg(definition: AvatarDefinition, { eyes, face }: { eyes: boolean; face: boolean }): string {
  // Also validates the feature paths and the mouth used below.
  const shape = avatarSilhouette(definition);
  const box = 100 + 2 * MARGIN;
  const marks: string[] = [];
  if (eyes) {
    for (const e of shape.eyes) {
      marks.push(
        `<rect x="${num(e.x)}" y="${num(e.y)}" width="${num(e.width)}" height="${num(e.height)}" rx="${num(Math.min(e.width, e.height) / 2)}" fill="currentColor"/>`,
      );
    }
  }
  if (face) {
    for (const f of noses(definition)) marks.push(`<path d="${f.path}" fill="currentColor"/>`);
    if (definition.mouth) {
      // The engine's resting smile: a parabola that hangs a fifth of its width.
      const { x, y, width } = definition.mouth;
      marks.push(
        `<path d="M${num(x - width / 2)} ${num(y)}Q${num(x)} ${num(y + 0.4 * width)} ${num(x + width / 2)} ${num(y)}" stroke="currentColor" stroke-width="${MOUTH_LINE}" stroke-linecap="round"/>`,
      );
    }
  }
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${-MARGIN} ${-MARGIN} ${box} ${box}" fill="none">` +
    `<path d="${shape.outline}" stroke="currentColor" stroke-width="${LINE}" stroke-linejoin="round"/>` +
    `${marks.join("")}</svg>\n`
  );
}
