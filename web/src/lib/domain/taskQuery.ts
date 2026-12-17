// Pure queries over the task list: which tasks a view shows, in which order
// and in which groups. Views render these; nothing here touches the network.

import type { Project, Task, TaskPatch, TaskStatus } from "#lib/api/types.ts";
import {
  addDays,
  dayHeading,
  countedDay,
  daysBetween,
  dueDay,
  parseDay,
  withDay,
} from "./dates.ts";
import { byRank, byRules, type RuleCompare } from "./ordering.ts";
import { priorityLabels, priorityRank } from "./priority.ts";
import { byTitle } from "./projects.ts";
import { deadlineOf, dueFields, dueOf } from "./taskDates.ts";
import type { TagLookup } from "./tags.ts";

/**
 * Which tasks a list page shows: a list, the tasks of a tag (`area`, a tag
 * id) and the tags nested under it (`within`, the tag included), or the tasks
 * of a project (their subtasks show under them).
 */
export type TaskScope =
  | { list: "today" | "inbox" | "anytime" | "logbook" }
  | { area: string; within: ReadonlySet<string> }
  | { project: string };

export interface TaskGroup {
  key: string;
  title: string;
  tone?: "default" | "danger" | "accent";
  /** First day of the group (agenda days and months), for jumping. */
  day?: string;
  /** The area (tag id) of an area group; its rows do not repeat this tag. */
  area?: string;
  /** The project of a project group; its rows do not repeat it. */
  project?: string;
  /**
   * Whether rows show their date chip, over the view's default: month groups
   * need it (the heading is not a day), triage rows do without.
   */
  showDate?: boolean;
  /** What a task dropped here changes to; without it, the group takes none. */
  drop?: (t: Task) => TaskPatch;
  /** Tasks whose day passed: each needs a decision, not a silent rollover. */
  triage?: boolean;
  tasks: Task[];
}

/** What a list's rows are grouped by. */
export type TaskGrouping = "none" | "priority" | "area" | "project";

/** A task dropped on a day moves there, keeping its time of day. */
const dropOnDay = (day: string) => (t: Task) =>
  dueFields(withDay(dueOf(t), day));

export const isOpen = (t: Task) =>
  t.status !== "done" && t.status !== "cancelled";

/** Days ahead a deadline shows in Today. */
export const DEADLINE_SOON = 2;

/** Today's rows: planned for today or before, or a deadline coming up. */
export function inToday(t: Task, today: string): boolean {
  const due = dueOf(t);
  const deadline = deadlineOf(t);
  return (
    (!!due && dueDay(due) <= today) ||
    (!!deadline && dueDay(deadline) <= addDays(today, DEADLINE_SOON))
  );
}

/** The day a task is planned for, or "". */
const plannedDay = (t: Task) => {
  const due = dueOf(t);
  return due ? dueDay(due) : "";
};

/** The day a task shows on: its planned day, else its deadline's. */
const dayOf = (t: Task) => {
  const deadline = deadlineOf(t);
  return plannedDay(t) || (deadline ? dueDay(deadline) : "");
};

/** Whether a task has a planned day or a deadline. */
export const isDated = (t: Task) => !!(dueOf(t) || deadlineOf(t));

/** Higher priority first, then by due (undated last), then in the user's order. */
export function byPriority(a: Task, b: Task): number {
  return byRules(a, b) || byRank(a, b);
}

/** Sorts by a view's rules, then in the user's order. */
function sortBy(rules: RuleCompare) {
  return (a: Task, b: Task) => rules(a, b) || byRank(a, b);
}

const byClosedDesc = (a: Task, b: Task) =>
  (b.closedAt ?? 0) - (a.closedAt ?? 0);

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
    return isOpen(t) && t.tagIds.some((id) => scope.within.has(id));
  if ("project" in scope) return isOpen(t) && t.projectId === scope.project;
  switch (scope.list) {
    case "today":
      return isOpen(t) && inToday(t, today);
    case "inbox":
      return isOpen(t) && !isDated(t) && !t.parentId;
    case "anytime":
      return isOpen(t);
    case "logbook":
      return !isOpen(t);
  }
}

export interface GroupOptions {
  /** Ids that stay visible though they no longer match (just completed). */
  keep?: ReadonlySet<string>;
  /** The view's sort; ties keep the user's order. */
  rules?: RuleCompare;
  /** Not for Today and the Logbook, which have their own groups. */
  group?: TaskGrouping;
  /** Areas of tags, for grouping by area. */
  tags?: TagLookup;
  /** The project of a task, for grouping by project. */
  projectOf?: (t: Task) => Project | undefined;
}

/** Grouped rows of a list page, each group sorted by the view's rules. */
export function scopeGroups(
  all: Task[],
  scope: TaskScope,
  today: string,
  {
    keep = new Set(),
    rules = byRules,
    group = "none",
    tags,
    projectOf,
  }: GroupOptions = {},
): TaskGroup[] {
  const matches = all.filter(
    (t) =>
      inScope(t, scope, today) ||
      (keep.has(t.id) && inScope({ ...t, status: "todo" }, scope, today)),
  );
  const list = rows(matches);

  if ("list" in scope && scope.list === "logbook") {
    return groupBy(list.sort(byClosedDesc), (t) => {
      const day = t.closedAt ? countedDay(new Date(t.closedAt)) : "";
      return {
        key: day || "-",
        title: day ? dayHeading(day, today) : "Earlier",
        day,
      };
    });
  }
  list.sort(sortBy(rules));

  if ("list" in scope && scope.list === "today") {
    const planned = plannedDay;
    const earlier = list.filter((t) => planned(t) && planned(t) < today);
    const groups: TaskGroup[] = [];
    if (earlier.length)
      groups.push({
        key: "triage",
        title: "Unfinished",
        tone: "danger",
        showDate: false,
        triage: true,
        tasks: earlier,
      });
    // Today stays a drop target even when it is empty.
    groups.push({
      key: "today",
      title: "Today",
      drop: dropOnDay(today),
      tasks: list.filter((t) => planned(t) === today),
    });
    const deadlines = list
      .filter((t) => !planned(t) || planned(t) > today)
      .sort((a, b) => (deadlineOf(a) ?? "").localeCompare(deadlineOf(b) ?? ""));
    if (deadlines.length)
      groups.push({ key: "deadlines", title: "Deadlines", tasks: deadlines });
    return groups;
  }

  switch (group) {
    case "none":
      return [{ key: "all", title: "", tasks: list }];
    case "priority":
      return groupBy(
        list.sort(
          (a, b) => priorityRank[b.priority] - priorityRank[a.priority],
        ),
        ({ priority }) => ({
          key: priority,
          title:
            priority === "none"
              ? priorityLabels.none
              : `${priorityLabels[priority]} priority`,
          drop: () => ({ priority }),
        }),
      );
    case "area": {
      const areaOf = (t: Task) =>
        t.tagIds[0] ? tags?.area(t.tagIds[0]) : undefined;
      return groupBy(list.sort(withoutFirst(areaOf, byRank)), (t) => {
        const area = areaOf(t);
        return {
          key: area?.id ?? "-",
          title: area?.name ?? "",
          area: area?.id,
        };
      });
    }
    case "project": {
      const of = (t: Task) => projectOf?.(t);
      return groupBy(list.sort(withoutFirst(of, byTitle)), (t) => {
        const project = of(t);
        return {
          key: project?.id ?? "-",
          title: project?.title ?? "",
          project: project?.id,
          drop: () => ({ projectId: project?.id ?? null }),
        };
      });
    }
  }
}

/** Orders tasks by what they belong to, those without one first. */
function withoutFirst<T>(
  of: (t: Task) => T | undefined,
  compare: (a: T, b: T) => number,
) {
  return (a: Task, b: Task) => {
    const [x, y] = [of(a), of(b)];
    return x && y ? compare(x, y) : Number(!!x) - Number(!!y);
  };
}

/** Rows in display order, for keyboard navigation and range selection. */
export function flatten(groups: TaskGroup[]): Task[] {
  return groups.flatMap((g) => g.tasks);
}

/** Groups in the order their first task comes. */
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
 * Upcoming: unfinished, then every day of the coming week (empty days
 * included), then the rest of this month and each later month with dated
 * rows. A task shows on its planned day, else on its deadline.
 */
export function agenda(
  all: Task[],
  today: string,
  { keep = new Set(), rules = byRules }: GroupOptions = {},
): TaskGroup[] {
  const dated = rows(
    all.filter((t) => dayOf(t) && (isOpen(t) || keep.has(t.id))),
  ).sort(sortBy(rules));
  const groups: TaskGroup[] = [];
  const overdue = dated.filter((t) => dayOf(t) < today);
  if (overdue.length)
    groups.push({
      key: "triage",
      title: "Unfinished",
      tone: "danger",
      showDate: false,
      triage: true,
      tasks: overdue,
    });

  const byDay = new Map<string, Task[]>();
  for (const t of dated) {
    const day = dayOf(t);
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
      drop: dropOnDay(day),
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
 * titles beat prefixes, which beat word starts, substrings, notes and tags,
 * and finally loose (in-order letters) matches. Open tasks always rank above
 * closed ones. `pathOf` names a task's tags.
 */
export function searchScore(
  task: Task,
  query: string,
  pathOf: (tagId: string) => string = () => "",
): number {
  const q = query.trim().toLowerCase();
  if (!q) return 0;
  const title = task.title.toLowerCase();
  let score = 0;
  if (title === q) score = 6;
  else if (title.startsWith(q)) score = 5;
  else if (title.includes(` ${q}`)) score = 4;
  else if (title.includes(q)) score = 3;
  else if (
    task.notes?.toLowerCase().includes(q) ||
    task.url?.toLowerCase().includes(q) ||
    task.tagIds.some((id) => pathOf(id).toLowerCase().includes(q))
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
 * Tasks matching `query`, best first. Closed tasks with the same title (the
 * past runs of a repeating task) show once.
 */
export function searchTasks(
  all: Task[],
  query: string,
  limit = 50,
  pathOf?: (tagId: string) => string,
): Task[] {
  const seen = new Set<string>();
  return all
    .map((t) => ({ t, s: searchScore(t, query, pathOf) }))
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
  status: TaskStatus;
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
  const open = scopeGroups(all, scope, today, { rules })
    .flatMap((g) => g.tasks)
    .sort(sortBy(rules));
  const since = parseDay(addDays(today, -6)).getTime();
  const done = rows(
    all.filter(
      (t) =>
        t.status === "done" &&
        (t.closedAt ?? 0) >= since &&
        inScope({ ...t, status: "todo" }, scope, today),
    ),
  ).sort(byClosedDesc);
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
