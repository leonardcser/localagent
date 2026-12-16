import type { Occurrence } from "#lib/api/types.ts";
import { localDay } from "#lib/domain/dates.ts";
import {
  metGoal,
  progress,
  scheduled,
  section,
  slotDone,
  slotMissed,
  type TrackedHabit,
} from "#lib/domain/habits.ts";
import { byRank } from "#lib/domain/ordering.ts";
import { entries } from "#lib/stores/entries.svelte.ts";
import { slotKey } from "#lib/stores/habits.svelte.ts";
import { cn } from "#lib/ui/cn.ts";

/** One line of a routine: a habit, or one time of day of a habit. */
export interface Row {
  id: string;
  habit: TrackedHabit;
  slot: number;
  rank: string;
}

/** The day's habit rows in routine order. */
export function routine(habits: TrackedHabit[], day: string): Row[] {
  return habits
    .filter((h) => scheduled(h, day))
    .flatMap((habit) =>
      habit.slots.map((s, slot) => ({
        id: slotKey(habit.id, slot),
        habit,
        slot,
        rank: s.rank,
      })),
    )
    .toSorted(byRank);
}

/** Done or let go for the day. */
export function finished(r: Row, day: string): boolean {
  const entry = progress(r.habit, day);
  if (r.habit.weeklyGoal) return metGoal(entry) || slotMissed(entry, 0);
  return slotDone(r.habit, entry, r.slot) || slotMissed(entry, r.slot);
}

/** The open daily steps from the first, `count` of them, plus the rest of
 * the last one's stack: a stack is done in one go. */
export function upNext(rows: Row[], day: string, count: number): Row[] {
  const open = rows.filter(
    (r) => section(r.habit, day) === "daily" && !finished(r, day),
  );
  let end = Math.min(count, open.length);
  while (end < open.length && linked(open, end - 1).down) end++;
  return open.slice(0, end);
}

/** The stack a row belongs to, if any. */
export const stackOf = (r?: Row) => r?.habit.slots[r.slot].stack;

/** Whether row `i` shares a stack with the row above and the one below. */
export function linked(list: Row[], i: number) {
  const key = stackOf(list[i]);
  return {
    up: !!key && stackOf(list[i - 1]) === key,
    down: !!key && stackOf(list[i + 1]) === key,
  };
}

/** Stacked rows next to each other share one card: its edges for row `i`. */
export function stackCard(list: Row[], i: number) {
  const { up, down } = linked(list, i);
  if (!up && !down) return "";
  return cn(
    "bg-fill/60",
    !up && "mt-1 rounded-t-lg",
    !down && "mb-1 rounded-b-lg",
  );
}

/** The day's time blocks of each habit, by start. */
export function habitBlocks(day: string): Map<string, Occurrence[]> {
  const byHabit = new Map<string, Occurrence[]>();
  for (const o of entries.occurrences) {
    const habitId = entries.byId.get(o.entryId)?.habitId;
    if (!habitId || o.startOn || localDay(new Date(o.start)) !== day) continue;
    const list = byHabit.get(habitId);
    if (list) list.push(o);
    else byHabit.set(habitId, [o]);
  }
  for (const list of byHabit.values()) list.sort((a, b) => a.start - b.start);
  return byHabit;
}
