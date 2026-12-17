// How the user narrows and orders a page: a grouping, a sort and a filter, kept
// per page.

import type { Tag, Task } from "#lib/api/types.ts";
import { byRank, byRules, noRules, type RuleCompare } from "./ordering.ts";
import { deadlineOf, dueOf } from "./taskDates.ts";
import type { TagLookup } from "./tags.ts";
import type { TaskGrouping } from "./taskQuery.ts";

/** Dated first, by date; undated tasks tie. */
const byDate =
  (date: (t: Task) => string | undefined): RuleCompare =>
  (a, b) => {
    const [x, y] = [date(a), date(b)];
    if (!!x !== !!y) return x ? -1 : 1;
    return x && y ? x.localeCompare(y) : 0;
  };

export const groupingLabels: Record<TaskGrouping, string> = {
  none: "None",
  priority: "Priority",
  area: "Area",
  project: "Project",
};

export type TaskSort =
  | "priority"
  | "manual"
  | "due"
  | "deadline"
  | "added"
  | "title";

export const sortLabels: Record<TaskSort, string> = {
  priority: "Priority",
  manual: "Manual",
  due: "Planned date",
  deadline: "Deadline",
  added: "Newest",
  title: "Title",
};

/**
 * The rules of each sort. Tasks a sort ranks equal stay in the user's order,
 * so dragging works in every sort among its ties.
 */
export const sortRules: Record<TaskSort, RuleCompare> = {
  priority: byRules,
  manual: noRules,
  due: byDate(dueOf),
  deadline: byDate(deadlineOf),
  added: (a, b) => b.createdAt - a.createdAt,
  title: (a, b) =>
    a.title.localeCompare(b.title, undefined, {
      sensitivity: "base",
      numeric: true,
    }),
};

/** Which tasks a page keeps: `area` is an area's tag id; "" keeps untagged tasks. */
export interface TaskFilter {
  area: string | null;
  /** High priority only. */
  high: boolean;
}

export interface ViewOptions extends TaskFilter {
  group: TaskGrouping;
  sort: TaskSort;
}

export const defaultView: ViewOptions = {
  group: "none",
  sort: "priority",
  area: null,
  high: false,
};

/** Whether a page shows what it does by default. */
export function isDefaultView(v: ViewOptions, defaults: ViewOptions): boolean {
  return (
    v.group === defaults.group && v.sort === defaults.sort && !isFiltered(v)
  );
}

/** Whether a filter may hide tasks. */
export const isFiltered = (f: TaskFilter) => f.area !== null || f.high;

export function matchesFilter(
  t: Task,
  f: TaskFilter,
  tags: TagLookup,
): boolean {
  if (f.high && t.priority !== "high") return false;
  if (f.area === null) return true;
  if (f.area === "") return t.tagIds.length === 0;
  return t.tagIds.some((id) => tags.area(id)?.id === f.area);
}

/** The areas (top-level tags) of tasks, in the user's order. */
export function areasOf(tasks: Task[], tags: TagLookup): Tag[] {
  const areas = new Map<string, Tag>();
  for (const t of tasks)
    for (const id of t.tagIds) {
      const area = tags.area(id);
      if (area) areas.set(area.id, area);
    }
  return [...areas.values()].sort(byRank);
}

/** Reads stored options, falling back to the page's defaults for anything unknown. */
export function parseView(
  raw: string | null,
  defaults: ViewOptions,
): ViewOptions {
  try {
    const v = JSON.parse(raw ?? "{}") as Partial<ViewOptions>;
    return {
      group: v.group && v.group in groupingLabels ? v.group : defaults.group,
      sort: v.sort && v.sort in sortRules ? v.sort : defaults.sort,
      area: typeof v.area === "string" ? v.area : null,
      high: v.high === true,
    };
  } catch {
    return { ...defaults };
  }
}
