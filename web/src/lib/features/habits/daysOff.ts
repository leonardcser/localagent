import type { DayOff } from "#lib/api/types.ts";
import { addDays, parseDay } from "#lib/domain/dates.ts";
import { habits } from "#lib/stores/habits.svelte.ts";

const date = (day: string) =>
  parseDay(day).toLocaleDateString("en-GB", { day: "numeric", month: "short" });

/** "12 Mar", "12 Mar - 15 Mar" (last day shown), or "From 12 Mar" while open. */
export function dayOffRange(d: DayOff): string {
  if (!d.endOn) return `From ${date(d.startOn)}`;
  const last = addDays(d.endOn, -1);
  return last === d.startOn
    ? date(d.startOn)
    : `${date(d.startOn)} - ${date(last)}`;
}

/** Who a day off is for: one habit's title, or every habit. */
export function dayOffScope(d: DayOff): string {
  if (!d.habitId) return "All habits";
  return habits.all.find((h) => h.id === d.habitId)?.title ?? "Habit";
}

/** Days off still to come or under way, soonest first. */
export function upcoming(list: DayOff[], today: string): DayOff[] {
  return list
    .filter((d) => !d.endOn || d.endOn > today)
    .toSorted((a, b) => a.startOn.localeCompare(b.startOn));
}

/** Ends a day off so habits count again from `today`; one not begun yet is dropped. */
export function resume(d: DayOff, today: string) {
  return d.startOn >= today
    ? habits.removeDayOff(d.id)
    : habits.updateDayOff(d.id, { endOn: today });
}
