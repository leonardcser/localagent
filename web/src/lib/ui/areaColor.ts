import { tagPath } from "#lib/domain/tags.ts";

// Hues far enough apart to tell areas apart at a glance, without the yellows
// that turn muddy as a dark fill. Blue (the accent's 258) marks untagged
// items and red (the flag's 24) marks flagged ones, so areas use neither.
const HUES = [55, 145, 195, 225, 300, 345];
const ACCENT_HUE = 258;
/** The hue of flagged items, the flag's red. */
export const FLAG_HUE = 24;

function hash(s: string): number {
  let h = 0;
  for (const c of s) h = (h * 31 + c.charCodeAt(0)) | 0;
  return Math.abs(h);
}

/** A stable hue for an area (the top level of a tag). */
export function areaHue(area: string): number {
  return HUES[hash(area) % HUES.length];
}

/** The hue of something tagged: its first tag's area, or the accent's. */
export function tagsHue(tags: string[] | undefined): number {
  const first = tags?.[0];
  return first ? areaHue(tagPath(first)[0]) : ACCENT_HUE;
}

/** The mark color of a hue (dots, rings, a selected block). */
export const markColor = (hue: number) =>
  `oklch(var(--area-l) var(--area-c) ${hue})`;

/** The quiet fill of a hue (a time block). */
export const fillColor = (hue: number) =>
  `oklch(var(--area-fill-l) var(--area-fill-c) ${hue})`;
