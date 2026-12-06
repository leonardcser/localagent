import type { Block, Task } from "#lib/api/types.ts";
import {
  atMinutes,
  daysTouched,
  layoutOverlaps,
  minutesOn,
  parseMinutes,
} from "#lib/domain/calendar.ts";
import { dueDay, dueTime } from "#lib/domain/dates.ts";

/** How long a task with a due time is drawn on the hour grid. */
export const TASK_MINUTES = 30;

/** Something drawn on the calendar: a time block, or a task on its due day. */
export type CalendarItem =
  | {
      kind: "block";
      id: string;
      block: Block;
      task?: Task;
      title: string;
      start: number;
      end: number;
      done: boolean;
    }
  | {
      kind: "task";
      id: string;
      task: Task;
      title: string;
      day: string;
      /** Wall-clock minutes of the due time; undefined for an all-day task. */
      minutes?: number;
      done: boolean;
    };

export type ItemKind = CalendarItem["kind"];

export function itemKey(kind: ItemKind, id: string): string {
  return `${kind}:${id}`;
}

export function key(item: CalendarItem): string {
  return itemKey(item.kind, item.id);
}

/**
 * Items for the calendar: every block with a known task, and every task with
 * a due date. Done tasks stay visible (muted) so the past reads true.
 */
export function buildItems(tasks: Task[], blocks: Block[]): CalendarItem[] {
  const byId = new Map(tasks.map((t) => [t.id, t]));
  const out: CalendarItem[] = [];
  for (const b of blocks) {
    const task = byId.get(b.taskId);
    if (!task) continue;
    out.push({
      kind: "block",
      id: b.id,
      block: b,
      task,
      title: task.title,
      start: b.startAtMs,
      end: b.endAtMs,
      done: task.status === "done",
    });
  }
  for (const t of tasks) {
    if (!t.due) continue;
    const time = dueTime(t.due);
    out.push({
      kind: "task",
      id: t.id,
      task: t,
      title: t.title,
      day: dueDay(t.due),
      minutes: time ? (parseMinutes(time) ?? undefined) : undefined,
      done: t.status === "done",
    });
  }
  return out;
}

/** Start and end in epoch ms of an item on the hour grid. */
export function interval(item: CalendarItem): { start: number; end: number } {
  if (item.kind === "block") return { start: item.start, end: item.end };
  const start = atMinutes(item.day, item.minutes ?? 0);
  return { start, end: start + TASK_MINUTES * 60_000 };
}

export function isTimed(item: CalendarItem): boolean {
  return item.kind === "block" || item.minutes !== undefined;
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

/** All-day tasks per day. Open tasks first, then by title. */
export function allDayByDay(
  items: CalendarItem[],
): Map<string, CalendarItem[]> {
  const out = new Map<string, CalendarItem[]>();
  for (const item of items) {
    if (item.kind !== "task" || item.minutes !== undefined) continue;
    const list = out.get(item.day) ?? [];
    list.push(item);
    out.set(item.day, list);
  }
  for (const list of out.values())
    list.sort(
      (a, b) =>
        Number(a.done) - Number(b.done) || a.title.localeCompare(b.title),
    );
  return out;
}

/** Everything on a day, in time order, for month cells: all-day first. */
export function itemsOnDay(items: CalendarItem[], day: string): CalendarItem[] {
  const start = atMinutes(day, 0);
  const end = atMinutes(day, 1440);
  return items
    .filter((item) => {
      if (item.kind === "task") return item.day === day;
      return item.start < end && item.end > start;
    })
    .sort(
      (a, b) =>
        sortKey(a, day) - sortKey(b, day) || a.title.localeCompare(b.title),
    );
}

function sortKey(item: CalendarItem, day: string): number {
  if (!isTimed(item)) return -1;
  return minutesOn(interval(item).start, day);
}
