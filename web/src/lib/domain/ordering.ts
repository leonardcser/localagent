// Manual order. Views sort by rules first (flagged, due); among tasks the
// rules rank equal, the user's order decides. These functions say where a
// task may be moved in a view and which order values put it there.

import type { Task } from "#lib/api/types.ts";

/** Compares two tasks by a view's rules only; 0 means the user's order decides. */
export type RuleCompare = (a: Task, b: Task) => number;

/** Flagged first, then by due (undated last): the rules of task lists. */
export const byRules: RuleCompare = (a, b) => {
  if (!!a.flagged !== !!b.flagged) return a.flagged ? -1 : 1;
  if (!!a.due !== !!b.due) return a.due ? -1 : 1;
  if (a.due && b.due && a.due !== b.due) return a.due.localeCompare(b.due);
  return 0;
};

/** No rules: subtasks are in the user's order only. */
export const noRules: RuleCompare = () => 0;

/** The user's order, then age for tasks never moved apart. */
export const byOrder = (a: Task, b: Task): number =>
  a.order - b.order || a.createdAtMs - b.createdAtMs;

/**
 * The positions `task` may take in `list` (the view's rows without it): the
 * slots among the rows its rules rank equal to it. Returns [first, last],
 * inclusive; first === last when nothing can move.
 */
export function slots(
  list: Task[],
  task: Task,
  rules: RuleCompare,
): [number, number] {
  let first = 0;
  while (first < list.length && rules(list[first], task) < 0) first++;
  let last = first;
  while (last < list.length && rules(list[last], task) === 0) last++;
  return [first, last];
}

/** Clamps a wanted position to the slots `task` may take. */
export function clampSlot(
  list: Task[],
  task: Task,
  index: number,
  rules: RuleCompare,
): number {
  const [first, last] = slots(list, task, rules);
  return Math.max(first, Math.min(last, index));
}

/**
 * The order changes that put `task` at `index` of `list` (the view's rows
 * without it, `index` within its slots). Usually one: the midpoint of its new
 * neighbors among its equals. When the neighbors share one order value there
 * is no room between them, so the equals are renumbered.
 */
export function reorder(
  list: Task[],
  task: Task,
  index: number,
  rules: RuleCompare,
): { id: string; order: number }[] {
  const [first, last] = slots(list, task, rules);
  const peers = list.slice(first, last);
  const at = Math.max(0, Math.min(peers.length, index - first));
  const before = peers[at - 1];
  const after = peers[at];

  let order: number;
  if (before && after) order = (before.order + after.order) / 2;
  else if (before) order = before.order + 1;
  else if (after) order = after.order - 1;
  else return [];

  const fits =
    (!before || order > before.order) && (!after || order < after.order);
  if (fits) return order === task.order ? [] : [{ id: task.id, order }];

  // Renumber the equals in their new arrangement, from the lowest value up.
  const arranged = [...peers.slice(0, at), task, ...peers.slice(at)];
  const base = Math.min(...arranged.map((t) => t.order));
  return arranged
    .map((t, i) => ({ id: t.id, order: base + i }))
    .filter((u, i) => u.order !== arranged[i].order);
}
