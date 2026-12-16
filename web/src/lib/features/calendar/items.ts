import type {
  Entry,
  Habit,
  Occurrence,
  Project,
  Task,
} from "#lib/api/types.ts";
import {
  atMinutes,
  daysTouched,
  layoutOverlaps,
  minutesOn,
  parseMinutes,
} from "#lib/domain/calendar.ts";
import { addDays, dueDay, dueTime, localDay } from "#lib/domain/dates.ts";
import { isDone, type TrackedHabit } from "#lib/domain/habits.ts";
import { dueOf } from "#lib/domain/taskDates.ts";
import { isOpen } from "#lib/domain/taskQuery.ts";

/** What a time block is reserved for. */
export type Owner =
  | { taskId: string }
  | { habitId: string }
  | { projectId: string };

/** What kind of thing an owner is, in words. */
export function ownerKind(owner: Owner): string {
  return "taskId" in owner ? "Task" : "habitId" in owner ? "Habit" : "Project";
}

/** Something a block or session can be for, as a picker lists it. */
export interface OwnerMatch {
  id: string;
  owner: Owner;
  title: string;
  /** Habits and projects show their icon. */
  look?: { icon: string; hue?: number };
}

/** Rank exact matches before limiting recent tasks so Enter never creates a duplicate. */
export function matchingOwners(
  tasks: Task[],
  habits: Habit[],
  projects: Project[],
  query: string,
): OwnerMatch[] {
  const q = query.trim().toLowerCase();
  const rank = (item: { title: string }) => {
    const title = item.title.toLowerCase();
    return title === q ? 0 : title.startsWith(q) ? 1 : 2;
  };
  const has = (item: { title: string }) => item.title.toLowerCase().includes(q);
  const recent = tasks
    .filter((t) => isOpen(t) && has(t))
    .sort((a, b) => rank(a) - rank(b) || b.updatedAt - a.updatedAt)
    .slice(0, q ? 6 : 3)
    .map((t) => ({ id: t.id, owner: { taskId: t.id }, title: t.title }));
  const active = habits
    .filter((h) => !h.endOn && has(h))
    .map((h) => ({
      id: h.id,
      owner: { habitId: h.id },
      title: h.title,
      look: h,
    }));
  const working = projects
    .filter((p) => p.status === "active" && has(p))
    .map((p) => ({
      id: p.id,
      owner: { projectId: p.id },
      title: p.title,
      look: p,
    }));
  const matches: OwnerMatch[] = [...recent, ...active, ...working];
  return q ? matches.sort((a, b) => rank(a) - rank(b)) : matches;
}

/** How long a task with a due time is drawn on the hour grid. */
export const TASK_MINUTES = 30;

/** An occurrence's id among the calendar's items: its entry and, in a series, which one. */
export function occurrenceId(o: Pick<Occurrence, "entryId" | "recurrenceId">) {
  return o.recurrenceId ? `${o.entryId}@${o.recurrenceId}` : o.entryId;
}

/** Something drawn on the calendar: an occurrence of an entry, or a task on its due day. */
export type CalendarItem = EntryItem | TaskItem;

export interface EntryItem {
  kind: "entry";
  id: string;
  entry: Entry;
  occurrence: Occurrence;
  task?: Task;
  habit?: TrackedHabit;
  project?: Project;
  title: string;
  start: number;
  end: number;
  /** All-day: drawn in the all-day row over the days [startOn, endOn). */
  allDay: boolean;
  done: boolean;
  /** From a local calendar; remote ones are read-only. */
  editable: boolean;
}

export interface TaskItem {
  kind: "task";
  id: string;
  task: Task;
  title: string;
  day: string;
  /** Wall-clock minutes of the due time; undefined for an all-day task. */
  minutes?: number;
  done: boolean;
}

export type ItemKind = CalendarItem["kind"];

export function itemKey(kind: ItemKind, id: string): string {
  return `${kind}:${id}`;
}

export function key(item: CalendarItem): string {
  return itemKey(item.kind, item.id);
}

/**
 * Occurrences take their title from their entry or its owner, and tasks show
 * on their due day. Habit blocks share a check-in for their local start day,
 * even if there are several blocks that day. A block whose task isn't listed
 * (filtered out) is left out with it.
 */
export function buildItems(
  tasks: Task[],
  entries: Map<string, Entry>,
  occurrences: Occurrence[],
  habits: TrackedHabit[],
  projects: Map<string, Project>,
  editable: (calendarId: string) => boolean,
  today = localDay(),
): CalendarItem[] {
  const byTask = new Map(tasks.map((t) => [t.id, t]));
  const byHabit = new Map(habits.map((h) => [h.id, h]));
  const out: CalendarItem[] = [];
  for (const o of occurrences) {
    const entry = entries.get(o.entryId);
    if (!entry) continue;
    const task = entry.taskId ? byTask.get(entry.taskId) : undefined;
    const habit = entry.habitId ? byHabit.get(entry.habitId) : undefined;
    const project = entry.projectId ? projects.get(entry.projectId) : undefined;
    const title = entry.title
      ? o.title
      : (task?.title ?? habit?.title ?? project?.title);
    if (!title) continue;
    out.push({
      kind: "entry",
      id: occurrenceId(o),
      entry,
      occurrence: o,
      task,
      habit,
      project,
      title,
      start: o.start,
      end: o.end,
      allDay: !!o.startOn,
      done: habit
        ? isDone(habit, localDay(new Date(o.start)), today)
        : task
          ? task.status === "done"
          : entry.status === "cancelled",
      editable: editable(entry.calendarId),
    });
  }
  for (const t of tasks) {
    const due = dueOf(t);
    if (!due) continue;
    const time = dueTime(due);
    out.push({
      kind: "task",
      id: t.id,
      task: t,
      title: t.title,
      day: dueDay(due),
      minutes: time ? (parseMinutes(time) ?? undefined) : undefined,
      done: t.status === "done",
    });
  }
  return out;
}

/** Start and end in epoch ms of a timed item on the hour grid. */
export function interval(item: CalendarItem): { start: number; end: number } {
  if (item.kind === "entry") return { start: item.start, end: item.end };
  const start = atMinutes(item.day, item.minutes ?? 0);
  return { start, end: start + TASK_MINUTES * 60_000 };
}

export function isTimed(item: CalendarItem): boolean {
  return item.kind === "entry" ? !item.allDay : item.minutes !== undefined;
}

/** The days an all-day item covers. */
export function allDayDays(item: CalendarItem): string[] {
  if (item.kind === "task") return [item.day];
  const { startOn, endOn } = item.occurrence;
  const days: string[] = [];
  for (let d = startOn ?? ""; endOn && d < endOn; d = addDays(d, 1))
    days.push(d);
  return days;
}

/** An item's piece on one day of the hour grid, with its overlap layout. */
export interface Segment {
  item: CalendarItem;
  top: number;
  bottom: number;
  col: number;
  cols: number;
  depth: number;
  /** The item continues before or after this day. */
  clippedStart: boolean;
  clippedEnd: boolean;
}

/** Timed items laid out per day, in paint order: wall-clock minutes and overlap layout. */
export function segmentsByDay(
  items: CalendarItem[],
  days: string[],
): Map<string, Segment[]> {
  const wanted = new Set(days);
  const raw = new Map<string, Omit<Segment, "col" | "cols" | "depth">[]>();
  for (const item of items) {
    if (!isTimed(item)) continue;
    const { start, end } = interval(item);
    for (const day of daysTouched(start, end)) {
      if (!wanted.has(day)) continue;
      const top = minutesOn(start, day);
      const bottom = minutesOn(end, day);
      const list = raw.get(day) ?? [];
      list.push({
        item,
        top,
        bottom,
        clippedStart: top === 0 && start < atMinutes(day, 0),
        clippedEnd: bottom === 1440 && end > atMinutes(day, 1440),
      });
      raw.set(day, list);
    }
  }
  const out = new Map<string, Segment[]>();
  for (const [day, list] of raw) {
    // A short item still takes 15 minutes of room, so its title fits.
    const layout = layoutOverlaps(
      list.map((s) => ({
        id: key(s.item),
        start: s.top,
        end: Math.max(s.bottom, s.top + 15),
      })),
    );
    const order = [...layout.keys()];
    out.set(
      day,
      list
        .map((s) => {
          const { col, cols, depth } = layout.get(key(s.item)) ?? {
            col: 0,
            cols: 1,
            depth: 0,
          };
          return { ...s, col, cols, depth };
        })
        .sort(
          (a, b) => order.indexOf(key(a.item)) - order.indexOf(key(b.item)),
        ),
    );
  }
  return out;
}

/** Events before tasks, open before done, then by title. */
function allDayOrder(a: CalendarItem, b: CalendarItem): number {
  return (
    Number(a.kind === "task") - Number(b.kind === "task") ||
    Number(a.done) - Number(b.done) ||
    a.title.localeCompare(b.title)
  );
}

/** All-day events and tasks per day. */
export function allDayByDay(
  items: CalendarItem[],
): Map<string, CalendarItem[]> {
  const out = new Map<string, CalendarItem[]>();
  for (const item of items) {
    if (isTimed(item)) continue;
    for (const day of allDayDays(item)) {
      const list = out.get(day) ?? [];
      list.push(item);
      out.set(day, list);
    }
  }
  for (const list of out.values()) list.sort(allDayOrder);
  return out;
}

/** Everything on a day, in time order, for month cells: all-day first. */
export function itemsOnDay(items: CalendarItem[], day: string): CalendarItem[] {
  const start = atMinutes(day, 0);
  const end = atMinutes(day, 1440);
  return items
    .filter((item) => {
      if (!isTimed(item)) return allDayDays(item).includes(day);
      const span = interval(item);
      return span.start < end && span.end > start;
    })
    .sort((a, b) => {
      if (!isTimed(a) && !isTimed(b)) return allDayOrder(a, b);
      return (
        sortKey(a, day) - sortKey(b, day) || a.title.localeCompare(b.title)
      );
    });
}

function sortKey(item: CalendarItem, day: string): number {
  if (!isTimed(item)) return -1;
  return minutesOn(interval(item).start, day);
}
