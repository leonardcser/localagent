// Pure queries over the task list: which tasks a view shows, in which order
// and in which groups. Views render these; nothing here touches the network.

import type { Task } from "#lib/api/types.ts";
import {
  addDays,
  dayHeading,
  daysBetween,
  dueDay,
  localDay,
  parseDay,
} from "./dates.ts";
import { byOrder, byRules, type RuleCompare } from "./ordering.ts";
import { inArea, tagPath } from "./tags.ts";

/** Which tasks a list page shows. */
export type TaskScope =
  | { list: "today" | "inbox" | "anytime" | "logbook" }
  | { area: string };

export interface TaskGroup {
  key: string;
  title: string;
  tone?: "default" | "danger" | "accent";
  /** First day of the group (agenda days and months), for jumping. */
  day?: string;
  /** The area of an Anytime group; its rows do not repeat this tag. */
  area?: string;
  /** Rows show their date chip (month groups, where the heading is not a day). */
  showDate?: boolean;
  /** A day group: a task dropped here gets this due day. */
  dropDay?: string;
  tasks: Task[];
}

export const isOpen = (t: Task) => t.status !== "done";

/** Flagged first, then by due (undated last), then in the user's order. */
export function byPriority(a: Task, b: Task): number {
  return byRules(a, b) || byOrder(a, b);
}

/** Sorts by a view's rules, then in the user's order. */
function sortBy(rules: RuleCompare) {
  return (a: Task, b: Task) => rules(a, b) || byOrder(a, b);
}

const byDoneDesc = (a: Task, b: Task) => (b.doneAtMs ?? 0) - (a.doneAtMs ?? 0);

/**
 * Tasks shown as rows: top-level tasks, plus subtasks whose parent is not in
 * the same list (so a subtask due today still shows up in Today).
 */
function rows(tasks: Task[]): Task[] {
  const ids = new Set(tasks.map((t) => t.id));
  return tasks.filter((t) => !t.parentId || !ids.has(t.parentId));
}

function inScope(t: Task, scope: TaskScope, today: string): boolean {
  if ("area" in scope)
    return isOpen(t) && (t.tags ?? []).some((tag) => inArea(tag, scope.area));
  switch (scope.list) {
    case "today":
      return isOpen(t) && !!t.due && dueDay(t.due) <= today;
    case "inbox":
      return isOpen(t) && !t.due && !t.parentId;
    case "anytime":
      return isOpen(t);
    case "logbook":
      return !isOpen(t);
  }
}

/**
 * Grouped rows of a list page, each group sorted by `rules`. `keep` holds ids
 * that stay visible (just completed).
 */
export function scopeGroups(
  all: Task[],
  scope: TaskScope,
  today: string,
  keep: ReadonlySet<string> = new Set(),
  rules: RuleCompare = byRules,
): TaskGroup[] {
  const matches = all.filter(
    (t) =>
      inScope(t, scope, today) ||
      (keep.has(t.id) && inScope({ ...t, status: "todo" }, scope, today)),
  );
  const list = rows(matches);

  if ("list" in scope && scope.list === "logbook") {
    return groupBy(list.sort(byDoneDesc), (t) => {
      const day = t.doneAtMs ? localDay(new Date(t.doneAtMs)) : "";
      return {
        key: day || "-",
        title: day ? dayHeading(day, today) : "Earlier",
        day,
      };
    });
  }
  list.sort(sortBy(rules));

  if ("list" in scope && scope.list === "today") {
    const overdue = list.filter((t) => t.due && dueDay(t.due) < today);
    const due = list.filter((t) => !(t.due && dueDay(t.due) < today));
    if (overdue.length === 0)
      return [{ key: "today", title: "", dropDay: today, tasks: due }];
    const groups: TaskGroup[] = [
      {
        key: "overdue",
        title: "Overdue",
        tone: "danger",
        showDate: true,
        tasks: overdue,
      },
    ];
    // Today stays a drop target for overdue tasks even when it is empty.
    groups.push({ key: "today", title: "Today", dropDay: today, tasks: due });
    return groups;
  }

  if ("list" in scope && scope.list === "anytime") {
    // Grouped by area (the top level of the first tag), untagged first.
    const groups = groupBy(list, (t) => {
      const area = t.tags?.[0] ? tagPath(t.tags[0])[0] : "";
      return { key: area || "-", title: area, area };
    });
    return groups.sort((a, b) =>
      a.key === "-" ? -1 : b.key === "-" ? 1 : a.key.localeCompare(b.key),
    );
  }

  return [{ key: "all", title: "", tasks: list }];
}

/** Rows in display order, for keyboard navigation and range selection. */
export function flatten(groups: TaskGroup[]): Task[] {
  return groups.flatMap((g) => g.tasks);
}

function groupBy(
  tasks: Task[],
  keyOf: (t: Task) => Omit<TaskGroup, "tasks">,
): TaskGroup[] {
  const map = new Map<string, TaskGroup>();
  for (const t of tasks) {
    const head = keyOf(t);
    let g = map.get(head.key);
    if (!g) {
      g = { ...head, tasks: [] };
      map.set(head.key, g);
    }
    g.tasks.push(t);
  }
  return [...map.values()];
}

/** How many days the agenda always lists one by one, today included. */
export const AGENDA_DAYS = 7;

/**
 * Upcoming: overdue, then every day of the coming week (empty days included),
 * then the rest of this month and each later month with dated rows.
 */
export function agenda(
  all: Task[],
  today: string,
  keep: ReadonlySet<string> = new Set(),
  rules: RuleCompare = byRules,
): TaskGroup[] {
  const dated = rows(
    all.filter((t) => t.due && (isOpen(t) || keep.has(t.id))),
  ).sort(sortBy(rules));
  const groups: TaskGroup[] = [];
  const overdue = dated.filter((t) => dueDay(t.due ?? "") < today);
  if (overdue.length)
    groups.push({
      key: "overdue",
      title: "Overdue",
      tone: "danger",
      showDate: true,
      tasks: overdue,
    });

  const byDay = new Map<string, Task[]>();
  for (const t of dated) {
    const day = dueDay(t.due ?? "");
    if (day < today) continue;
    const list = byDay.get(day) ?? [];
    list.push(t);
    byDay.set(day, list);
  }

  for (let i = 0; i < AGENDA_DAYS; i++) {
    const day = addDays(today, i);
    groups.push({
      key: day,
      title: dayHeading(day, today),
      day,
      dropDay: day,
      tasks: byDay.get(day) ?? [],
    });
  }

  const after = addDays(today, AGENDA_DAYS);
  const later = [...byDay.entries()]
    .filter(([day]) => day >= after)
    .sort(([a], [b]) => a.localeCompare(b));
  for (const [day, list] of later) {
    const month = day.slice(0, 7);
    const last = groups.at(-1);
    if (last?.key === month) last.tasks.push(...list);
    else
      groups.push({
        key: month,
        title: monthTitle(day, today),
        day: month === today.slice(0, 7) ? after : `${month}-01`,
        showDate: true,
        tasks: [...list],
      });
  }
  return groups;
}

/** "Later in December", "January", "March 2028". */
export function monthTitle(day: string, today: string, locale = "en-GB") {
  const d = parseDay(day);
  if (day.slice(0, 7) === today.slice(0, 7))
    return `Later in ${d.toLocaleDateString(locale, { month: "long" })}`;
  // Months of the next twelve read without a year.
  const near = daysBetween(today, day) < 330;
  return d.toLocaleDateString(locale, {
    month: "long",
    year: near ? undefined : "numeric",
  });
}

/**
 * Search score of a task for `query`, or 0 when it does not match. Exact
 * titles beat prefixes, which beat word starts, substrings, notes and finally
 * loose (in-order letters) matches. Open tasks always rank above done ones.
 */
export function searchScore(task: Task, query: string): number {
  const q = query.trim().toLowerCase();
  if (!q) return 0;
  const title = task.title.toLowerCase();
  let score = 0;
  if (title === q) score = 6;
  else if (title.startsWith(q)) score = 5;
  else if (title.includes(` ${q}`)) score = 4;
  else if (title.includes(q)) score = 3;
  else if (
    task.description?.toLowerCase().includes(q) ||
    task.url?.toLowerCase().includes(q) ||
    task.tags?.some((t) => t.toLowerCase().includes(q))
  )
    score = 2;
  else if (q.length >= 3 && subsequence(q, title)) score = 1;
  if (!score) return 0;
  return isOpen(task) ? score + 10 : score;
}

function subsequence(q: string, s: string): boolean {
  let i = 0;
  for (const c of s) if (c === q[i] && ++i === q.length) return true;
  return false;
}

/**
 * Tasks matching `query`, best first. Done tasks with the same title (the
 * past runs of a repeating task) show once.
 */
export function searchTasks(all: Task[], query: string, limit = 50): Task[] {
  const seen = new Set<string>();
  return all
    .map((t) => ({ t, s: searchScore(t, query) }))
    .filter((x) => x.s > 0)
    .sort((a, b) => b.s - a.s || byPriority(a.t, b.t))
    .map((x) => x.t)
    .filter((t) => {
      if (isOpen(t)) return true;
      const key = t.title.toLowerCase();
      if (seen.has(key)) return false;
      seen.add(key);
      return true;
    })
    .slice(0, limit);
}

export interface BoardColumn {
  status: Task["status"];
  title: string;
  tasks: Task[];
}

/**
 * Board view of a list: To do, In progress, and Done (tasks of the list
 * completed in the last 7 days, newest first).
 */
export function boardColumns(
  all: Task[],
  scope: TaskScope,
  today: string,
  rules: RuleCompare = byRules,
): BoardColumn[] {
  const open = scopeGroups(all, scope, today, new Set(), rules)
    .flatMap((g) => g.tasks)
    .sort(sortBy(rules));
  const since = parseDay(addDays(today, -6)).getTime();
  const done = rows(
    all.filter(
      (t) =>
        !isOpen(t) &&
        (t.doneAtMs ?? 0) >= since &&
        inScope({ ...t, status: "todo" }, scope, today),
    ),
  ).sort(byDoneDesc);
  return [
    {
      status: "todo",
      title: "To do",
      tasks: open.filter((t) => t.status !== "doing"),
    },
    {
      status: "doing",
      title: "In progress",
      tasks: open.filter((t) => t.status === "doing"),
    },
    { status: "done", title: "Done", tasks: done },
  ];
}
