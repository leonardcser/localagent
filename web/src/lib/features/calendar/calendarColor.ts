import type { Calendar } from "#lib/api/types.ts";

/** The accent's hue, for calendars without a color. */
const DEFAULT_HUE = 258;

/** The hue of a calendar's events. */
export function calendarHue(c: Pick<Calendar, "hue"> | undefined): number {
  return c?.hue ?? DEFAULT_HUE;
}
