// Winning the day: the habit target reached and enough of the day's few
// focus tasks done, neither needing to be perfect. Statistics score past
// days; Today scores the day as it goes.

import type { Task } from "#lib/api/types.ts";
import { addDays, countedDay, dueDay } from "./dates.ts";
import { byRank } from "./ordering.ts";
import { dueOf } from "./taskDates.ts";
import { byPriority, inToday, isOpen } from "./taskQuery.ts";

/** Focus tasks a day can have: few enough that each one matters. */
export const maxFocus = 3;

/** The day a task is planned for, or "". */
const planned = (t: Task) => dueDay(dueOf(t) ?? "");

/** The day a done task counts as done on, or "". */
const doneOn = (t: Task) =>
  t.status === "done" && t.closedAt ? countedDay(new Date(t.closedAt)) : "";

/** `day`'s focus tasks in list order; cancelled ones no longer count. */
export function focusOn(tasks: Task[], day: string): Task[] {
  return tasks
    .filter((t) => t.status !== "cancelled" && t.focus.includes(day))
    .sort(byRank);
}

/** A focus task done on or before its focus day. */
export function focusDone(t: Task, day: string): boolean {
  const done = doneOn(t);
  return !!done && done <= day;
}

/** How `day`'s focus tasks stand: `needed` of them win it, all when fewer
 * than the target are set. */
export function focusScore(tasks: Task[], day: string, target: number) {
  const list = focusOn(tasks, day);
  const done = list.filter((t) => focusDone(t, day)).length;
  const needed = Math.min(target, list.length);
  return {
    done,
    total: list.length,
    needed,
    reached: done >= needed,
    remaining: Math.max(0, needed - done),
  };
}
export type FocusScore = ReturnType<typeof focusScore>;

/** Open focus tasks of the day before `day`: each one is a choice to carry
 * over or let go, never moved on its own. */
export function leftOver(tasks: Task[], day: string): Task[] {
  const before = addDays(day, -1);
  return focusOn(tasks, before).filter(
    (t) => isOpen(t) && !t.focus.includes(day),
  );
}

/** Days ahead a planned task is suggested as a focus. */
const PLANNED_SOON = 2;

/** Tasks worth focusing on for `day`, best first: yesterday's leftovers and
 * everything due, then while there is room, tasks planned for the next days
 * and important ones. */
export function focusCandidates(tasks: Task[], day: string, room = 8): Task[] {
  const left = leftOver(tasks, day);
  const carried = new Set(left.map((t) => t.id));
  const open = tasks.filter(
    (t) => isOpen(t) && !carried.has(t.id) && !t.focus.includes(day),
  );
  const due = open.filter((t) => inToday(t, day)).sort(byPriority);
  const soon = addDays(day, PLANNED_SOON);
  const next = open
    .filter(
      (t) =>
        !inToday(t, day) &&
        (t.priority === "high" || (!!planned(t) && planned(t) <= soon)),
    )
    .sort(byPriority);
  const shown = [...left, ...due];
  return [...shown, ...next.slice(0, Math.max(0, room - shown.length))];
}

/** The habit side of a day, as `dayScore` in habits.ts gives it. */
export interface HabitSide {
  total: number;
  remaining: number;
}

/** A won day: something to win, the habit target reached and enough focus
 * tasks done. Other tasks don't decide it. */
export function isWon(habits: HabitSide, focus: FocusScore): boolean {
  return (
    (habits.total > 0 || focus.total > 0) &&
    habits.remaining === 0 &&
    focus.reached
  );
}

/** Whether each day was won; null for a day with nothing to win. */
export function dayResults(
  days: string[],
  habitScore: (day: string) => HabitSide,
  tasks: Task[],
  focusTarget: number,
): (boolean | null)[] {
  return days.map((day) => {
    const habits = habitScore(day);
    const focus = focusScore(tasks, day, focusTarget);
    if (!habits.total && !focus.total) return null;
    return isWon(habits, focus);
  });
}

/**
 * Consistency rather than streaks: days won among the last `window` days
 * with something to win, the same for the window before, and the best
 * window yet. `results` run oldest first and end today; today only counts
 * once won, as it is still going.
 */
export function consistency(results: (boolean | null)[], window = 30) {
  const counted = results.map((r, i) =>
    i === results.length - 1 && !r ? null : r,
  );
  const tally = (from: number, to: number) => {
    let won = 0;
    let days = 0;
    for (const r of counted.slice(Math.max(0, from), Math.max(0, to))) {
      if (r === null) continue;
      days++;
      if (r) won++;
    }
    return { won, days };
  };
  const end = counted.length;
  const current = tally(end - window, end);
  const previous = tally(end - 2 * window, end - window);
  let best = current.won;
  for (let to = window; to < end; to++)
    best = Math.max(best, tally(to - window, to).won);
  return { ...current, previous, best, window };
}

/** Days from `from` through `to`, inclusive. */
export function daysBetweenInclusive(from: string, to: string): string[] {
  const out: string[] = [];
  for (let d = from; d <= to; d = addDays(d, 1)) out.push(d);
  return out;
}

export interface DayTally {
  /** Tasks done by the day they were planned for. */
  kept: number;
  /** Tasks planned for the day that were pushed back, done late or left open. */
  broken: number;
}

/** How a task did against the day it is planned for. */
export type Outcome = "kept" | "late" | "open";

export function outcome(t: Task): Outcome {
  if (t.status !== "done" || !t.closedAt) return "open";
  return doneOn(t) <= planned(t) ? "kept" : "late";
}

/** Counts a task on its planned `day`: left open, it breaks the day once over. */
export function addOutcome(
  d: DayTally,
  day: string,
  o: Outcome,
  today: string,
) {
  if (o === "kept") d.kept++;
  else if (o === "late" || day < today) d.broken++;
}

/** How far a day is toward being won, 0 to 1: the habits it needs and the
 * focus tasks it needs, each counted up to what is needed. */
export function winShare(
  habits: { done: number; required: number },
  focus: FocusScore,
): number {
  const need = habits.required + focus.needed;
  if (!need) return 0;
  return (
    (Math.min(habits.done, habits.required) +
      Math.min(focus.done, focus.needed)) /
    need
  );
}

/** The most days won in a row; days with nothing to win neither count nor
 * break the run. */
export function longestRun(results: (boolean | null)[]): number {
  let best = 0;
  let run = 0;
  for (const r of results) {
    if (r === null) continue;
    run = r ? run + 1 : 0;
    best = Math.max(best, run);
  }
  return best;
}
