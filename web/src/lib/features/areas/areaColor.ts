import { tagPath } from "#lib/domain/tags.ts";
import { areas } from "#lib/stores/areas.svelte.ts";

// The colors an area can have, in hue order. Blue (the accent's 258) marks
// untagged items and red (the flag's 24) marks flagged ones, so areas use
// neither.
export const AREA_HUES = [
  { hue: 55, name: "Orange" },
  { hue: 80, name: "Amber" },
  { hue: 105, name: "Yellow" },
  { hue: 125, name: "Lime" },
  { hue: 145, name: "Green" },
  { hue: 170, name: "Mint" },
  { hue: 195, name: "Teal" },
  { hue: 225, name: "Blue" },
  { hue: 280, name: "Violet" },
  { hue: 300, name: "Purple" },
  { hue: 325, name: "Magenta" },
  { hue: 345, name: "Pink" },
] as const;
// Areas without a chosen color get one of these, far enough apart to tell at
// a glance and without the yellows that turn muddy as a dark fill.
const DEFAULT_HUES = [55, 145, 195, 225, 300, 345];
const ACCENT_HUE = 258;
/** The hue of flagged items, the flag's red. */
export const FLAG_HUE = 24;

function hash(s: string): number {
  let h = 0;
  for (const c of s) h = (h * 31 + c.charCodeAt(0)) | 0;
  return Math.abs(h);
}

/** The hue an area gets from its name when none is chosen. */
export function defaultHue(area: string): number {
  return DEFAULT_HUES[hash(area) % DEFAULT_HUES.length];
}

/** The hue of an area (the top level of a tag): chosen, or from its name. */
export function areaHue(area: string): number {
  return areas.hue(area) ?? defaultHue(area);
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
