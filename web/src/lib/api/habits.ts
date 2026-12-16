import { request } from "./client.ts";
import { resource } from "./resource.ts";
import type { DayOff, Evening, Habit, HabitDay, HabitSlot } from "./types.ts";

/**
 * Settings of a habit; `null` clears the color, unit or archive day. A slot
 * without a rank goes last in the routine; one without a stack keeps its own,
 * and `null` takes it out.
 */
export type HabitPatch = Partial<
  Omit<
    Habit,
    | "id"
    | "slots"
    | "days"
    | "hue"
    | "unit"
    | "endOn"
    | "goalId"
    | "createdAt"
    | "updatedAt"
  >
> & {
  hue?: number | null;
  unit?: string | null;
  endOn?: string | null;
  goalId?: string | null;
  slots?: (Pick<HabitSlot, "label"> & {
    rank?: string;
    stack?: string | null;
  })[];
  /** Restoring an archived habit: the days since it was archived become a day off. */
  restoreOn?: string;
};

/** `null` clears the end (until resumed) or the note. */
export type DayOffPatch = Partial<Pick<DayOff, "habitId" | "startOn">> & {
  endOn?: string | null;
  note?: string | null;
};

export const habitApi = resource<Habit, HabitPatch>("/api/habits");
export const dayOffApi = resource<DayOff, DayOffPatch>("/api/days-off");

export function listHabits() {
  return request<{
    habits: Habit[];
    daysOff: DayOff[];
    target: number;
    evening: Evening;
  }>("GET", "/api/habits");
}

export function setTarget(target: number) {
  return request("PUT", "/api/habits/target", { target });
}

export function setEvening(evening: Evening) {
  return request("PUT", "/api/habits/evening", evening);
}

/** Stacks one time of day onto another's, or takes it out of its stack. */
export function stackSlot(
  id: string,
  slot: number,
  onto: { habitId: string; slot: number } | null,
) {
  return request<Habit>(
    "PUT",
    `/api/habits/${encodeURIComponent(id)}/slots/${slot}/stack`,
    { onto },
  );
}

/** Records a day; the goal stays the one it was first logged under. */
export function setDay(
  id: string,
  day: string,
  { amount, checked = 0, missed = 0 }: HabitDay,
) {
  return request<HabitDay>(
    "PUT",
    `/api/habits/${encodeURIComponent(id)}/days/${day}`,
    { amount, checked, missed },
  );
}
