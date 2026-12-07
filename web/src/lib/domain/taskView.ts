// How the user narrows and orders a page: a sort and a filter, kept per page.

import type { Task } from "#lib/api/types.ts";
import { byRules, type RuleCompare } from "./ordering.ts";
import { inArea, tagPath } from "./tags.ts";

export type TaskSort = "default" | "due" | "added" | "title";

export const sortLabels: Record<TaskSort, string> = {
  default: "Default",
  due: "Due date",
  added: "Newest",
  title: "Title",
};

/**
 * The rules of each sort. Tasks a sort ranks equal stay in the user's order,
 * so dragging works in every sort among its ties.
 */
export const sortRules: Record<TaskSort, RuleCompare> = {
  default: byRules,
  due: (a, b) => {
    if (!!a.due !== !!b.due) return a.due ? -1 : 1;
    return a.due && b.due ? a.due.localeCompare(b.due) : 0;
  },
  added: (a, b) => b.createdAtMs - a.createdAtMs,
  title: (a, b) =>
    a.title.localeCompare(b.title, undefined, {
      sensitivity: "base",
      numeric: true,
    }),
};

/** Which tasks a page keeps. `area` "" keeps untagged tasks. */
export interface TaskFilter {
  area: string | null;
  flagged: boolean;
}

export interface ViewOptions extends TaskFilter {
  sort: TaskSort;
}

export const defaultView: ViewOptions = {
  sort: "default",
  area: null,
  flagged: false,
};

export function isDefaultView(v: ViewOptions): boolean {
  return v.sort === "default" && v.area === null && !v.flagged;
}

export function matchesFilter(t: Task, f: TaskFilter): boolean {
  if (f.flagged && !t.flagged) return false;
  if (f.area === null) return true;
  const tags = t.tags ?? [];
  if (f.area === "") return tags.length === 0;
  return tags.some((tag) => inArea(tag, f.area ?? ""));
}

/** The areas (top-level tags) of tasks, sorted. */
export function areasOf(tasks: Task[]): string[] {
  const set = new Set<string>();
  for (const t of tasks)
    for (const tag of t.tags ?? []) set.add(tagPath(tag)[0]);
  return [...set].sort((a, b) => a.localeCompare(b));
}

/** Reads stored options, falling back to the defaults for anything unknown. */
export function parseView(raw: string | null): ViewOptions {
  try {
    const v = JSON.parse(raw ?? "{}") as Partial<ViewOptions>;
    return {
      sort: v.sort && v.sort in sortRules ? v.sort : "default",
      area: typeof v.area === "string" ? v.area : null,
      flagged: v.flagged === true,
    };
  } catch {
    return { ...defaultView };
  }
}
