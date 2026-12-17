import type { Tag } from "#lib/api/types.ts";
import { tags } from "#lib/stores/tags.svelte.ts";

// The colors an area can have, in hue order. Blue (the accent's 258) marks
// calendars without a color and red (the flag's 24) marks high priority, so
// areas use neither.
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
/** The hue of high-priority items, the flag's red. */
export const FLAG_HUE = 24;

function hash(s: string): number {
  let h = 0;
  for (const c of s) h = (h * 31 + c.charCodeAt(0)) | 0;
  return Math.abs(h);
}

/** The hue an area gets from its name when none is chosen. */
export function defaultHue(name: string): number {
  return DEFAULT_HUES[hash(name.toLowerCase()) % DEFAULT_HUES.length];
}

/** The hue of an area (a top-level tag): chosen, or from its name. */
export function areaHue(area: Tag): number {
  return area.hue ?? defaultHue(area.name);
}

/** The hue of something tagged: its first tag's area, if any. */
export function tagsHue(ids: string[]): number | undefined {
  const area = ids[0] ? tags.area(ids[0]) : undefined;
  return area && areaHue(area);
}

/** The mark color of a hue (dots, rings, icons). */
export const markColor = (hue: number) =>
  `oklch(var(--area-l) var(--area-c) ${hue})`;

/** The quiet fill of a hue (a time block). */
export const fillColor = (hue: number) =>
  `oklch(var(--area-fill-l) var(--area-fill-c) ${hue})`;

/** The solid surface of a hue, under accent text (an event). */
export const solidColor = (hue: number) =>
  `oklch(var(--area-solid-l) var(--area-solid-c) ${hue})`;
