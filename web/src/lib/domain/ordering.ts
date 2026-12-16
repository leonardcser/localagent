// Manual order. Views sort by rules first (a task's priority and due date, a
// habit's completion); among items the rules rank equal, the user's order
// decides. The user's order is a fractional index (`rank`), unique among
// siblings, so a move changes only the moved item.

import { generateKeyBetween } from "fractional-indexing";
import type { Task } from "#lib/api/types.ts";
import { priorityRank } from "./priority.ts";
import { dueOf } from "./taskDates.ts";

/** Anything the user puts in order. */
export interface Ordered {
  id: string;
  rank: string;
}

/** Compares two items by a view's rules only; 0 means the user's order decides. */
export type RuleCompare<T = Task> = (a: T, b: T) => number;

/** Higher priority first, then by due (undated last): the rules of task lists. */
export const byRules: RuleCompare = (a, b) => {
  const p = priorityRank[b.priority] - priorityRank[a.priority];
  if (p) return p;
  const [x, y] = [dueOf(a), dueOf(b)];
  if (!!x !== !!y) return x ? -1 : 1;
  return x && y ? x.localeCompare(y) : 0;
};

/** No rules: subtasks are in the user's order only. */
export const noRules: RuleCompare<unknown> = () => 0;

/** Ranks compare by code unit, as the server's do. */
export const compareRanks = (a: string, b: string) =>
  a < b ? -1 : a > b ? 1 : 0;

/** The user's order. */
export const byRank = (a: Ordered, b: Ordered): number =>
  compareRanks(a.rank, b.rank);

/**
 * The positions `item` may take in `list` (the view's rows without it): the
 * slots among the rows its rules rank equal to it. Returns [first, last],
 * inclusive; first === last when nothing can move.
 */
export function slots<T extends Ordered>(
  list: T[],
  item: T,
  rules: RuleCompare<T>,
): [number, number] {
  let first = 0;
  while (first < list.length && rules(list[first], item) < 0) first++;
  let last = first;
  while (last < list.length && rules(list[last], item) === 0) last++;
  return [first, last];
}

/** Clamps a wanted position to the slots `item` may take. */
export function clampSlot<T extends Ordered>(
  list: T[],
  item: T,
  index: number,
  rules: RuleCompare<T>,
): number {
  const [first, last] = slots(list, item, rules);
  return Math.max(first, Math.min(last, index));
}

/**
 * A rank right after `before`, or right before `after`, among `ranks` (every
 * sibling's, shown or not), so it never collides with a hidden sibling.
 */
export function rankBeside(
  ranks: string[],
  before?: string,
  after?: string,
): string {
  if (before !== undefined) {
    const next = ranks.filter((r) => r > before).sort(compareRanks)[0];
    return generateKeyBetween(before, next ?? null);
  }
  if (after !== undefined) {
    const prev = ranks
      .filter((r) => r < after)
      .sort(compareRanks)
      .at(-1);
    return generateKeyBetween(prev ?? null, after);
  }
  return generateKeyBetween(ranks.toSorted(compareRanks).at(-1) ?? null, null);
}

/** A rank after all of `ranks`. */
export const lastRank = (ranks: string[]) => rankBeside(ranks);

/**
 * The new rank that puts `item` at `index` of `list` (the view's rows without
 * it, `index` within its slots), or null when it stays. `ranks` are all of its
 * siblings' ranks.
 */
export function reorder<T extends Ordered>(
  list: T[],
  item: T,
  index: number,
  rules: RuleCompare<T>,
  ranks: string[],
): string | null {
  const [first, last] = slots(list, item, rules);
  const peers = list.slice(first, last);
  const at = Math.max(0, Math.min(peers.length, index - first));
  const before = peers[at - 1];
  const after = peers[at];
  if (!before && !after) return null;
  const others = ranks.filter((r) => r !== item.rank);
  const fits =
    (!before || item.rank > before.rank) && (!after || item.rank < after.rank);
  // Already in place unless another sibling sits between it and a neighbor.
  if (fits) {
    const between = others.some(
      (r) =>
        (before && r > before.rank && r < item.rank) ||
        (after && r < after.rank && r > item.rank),
    );
    if (!between) return null;
  }
  return rankBeside(others, before?.rank, before ? undefined : after?.rank);
}
