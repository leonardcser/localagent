import type { Task } from "#lib/api/types.ts";
import type { TagLookup } from "#lib/domain/tags.ts";
import { matchesFilter, type TaskFilter } from "#lib/domain/taskView.ts";
import type { CalendarItem } from "./items.ts";

/**
 * What the calendar draws. Habit blocks stay out unless asked for: the habits
 * page holds the routine. Area and priority narrow tasks and their blocks
 * only; events have their calendars to choose from.
 */
export interface CalendarFilter extends TaskFilter {
  events: boolean;
  tasks: boolean;
  habits: boolean;
  /** The strip of time actually worked, beside the hours. */
  sessions: boolean;
  /** Done tasks and habits, and cancelled events. */
  done: boolean;
}

export const defaultFilter: CalendarFilter = {
  events: true,
  tasks: true,
  habits: false,
  sessions: true,
  done: true,
  area: null,
  high: false,
};

export function isDefaultFilter(f: CalendarFilter): boolean {
  return (Object.keys(defaultFilter) as (keyof CalendarFilter)[]).every(
    (k) => f[k] === defaultFilter[k],
  );
}

/** Reads a stored filter, falling back to the defaults for anything unknown. */
export function parseFilter(raw: string | null): CalendarFilter {
  try {
    const v = JSON.parse(raw ?? "{}") as Partial<CalendarFilter>;
    const flag = (k: keyof Omit<CalendarFilter, "area">) =>
      typeof v[k] === "boolean" ? v[k] : defaultFilter[k];
    return {
      events: flag("events"),
      tasks: flag("tasks"),
      habits: flag("habits"),
      sessions: flag("sessions"),
      done: flag("done"),
      high: flag("high"),
      area: typeof v.area === "string" ? v.area : null,
    };
  } catch {
    return { ...defaultFilter };
  }
}

/** The tasks the calendar may show, before items are built from them. */
export function filterTasks(
  list: Task[],
  f: CalendarFilter,
  tags: TagLookup,
): Task[] {
  return f.tasks ? list.filter((t) => matchesFilter(t, f, tags)) : [];
}

/** Whether an item shows. A task's block goes with its task, so a block
 * whose task was filtered out stays out; project blocks show with tasks. */
export function shows(item: CalendarItem, f: CalendarFilter): boolean {
  if (item.done && !f.done) return false;
  if (item.kind === "task") return true;
  if (item.entry.taskId) return !!item.task;
  if (item.entry.habitId) return f.habits;
  if (item.entry.projectId) return f.tasks;
  return f.events;
}
