// What else was going on on a day, to read a habit's history by: the
// calendar's events and the days off.

import type { DayOff } from "#lib/api/types.ts";
import { addDays, parseDay } from "#lib/domain/dates.ts";
import { dayOffOn } from "#lib/domain/habits.ts";
import { entries } from "#lib/stores/entries.svelte.ts";
import { habits } from "#lib/stores/habits.svelte.ts";

const midnight = (day: string) => parseDay(day).getTime();

/** Loads the calendar for the days from `first` through `last`. */
export function coverDays(first: string, last: string) {
  return entries.cover(midnight(first), midnight(addDays(last, 1)));
}

/** Titles of the events (not time blocks) on a local day, by start. */
export function eventsOn(day: string): string[] {
  const [start, end] = [midnight(day), midnight(addDays(day, 1))];
  return entries.occurrences
    .filter(
      (o) =>
        o.start < end &&
        o.end > start &&
        !!entries.byId.get(o.entryId)?.title &&
        entries.byId.get(o.entryId)?.status !== "cancelled",
    )
    .toSorted((a, b) => a.start - b.start)
    .map((o) => o.title);
}

/** A day off for every habit covering `day`, if any. */
export function allOffOn(day: string): DayOff | undefined {
  return dayOffOn(
    habits.daysOff.filter((d) => !d.habitId),
    day,
  );
}
