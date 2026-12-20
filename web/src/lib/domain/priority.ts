import type { Priority, Task } from "#lib/api/types.ts";

/** Highest first, as menus list them. */
export const priorities: Priority[] = ["high", "medium", "low", "none"];

export const priorityRank: Record<Priority, number> = {
  none: 0,
  low: 1,
  medium: 2,
  high: 3,
};

export const priorityLabels: Record<Priority, string> = {
  high: "High",
  medium: "Medium",
  low: "Low",
  none: "No priority",
};

/** The key that sets a priority in task lists and menus. */
export const priorityKeys: Record<Priority, string> = {
  high: "1",
  medium: "2",
  low: "3",
  none: "0",
};

/** Text color of a priority's flag. */
export const priorityTone: Record<Priority, string> = {
  high: "text-danger",
  medium: "text-streak",
  low: "text-accent",
  none: "text-fg-muted",
};

/** Postpones after which a task asks to be broken down, booked or dropped. */
export const SLIP_LIMIT = 3;

/** Days it was planned for or in focus and not done, oldest first: pushed back,
 * or left open as a focus task before `today`. */
export const slippedDays = (t: Task, today: string): string[] =>
  [
    ...new Set([...t.postponed, ...t.focus.filter((day) => day < today)]),
  ].sort();

export const slips = (t: Task, today: string) => slippedDays(t, today).length;
