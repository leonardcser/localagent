import type { Calendar, Priority, Task } from "#lib/api/types.ts";
import { projectOf } from "#lib/domain/projects.ts";
import { FLAG_HUE, tagsHue } from "#lib/features/areas/areaColor.ts";
import { lookHue } from "#lib/features/icons/icons.ts";
import { calendars } from "#lib/stores/calendars.svelte.ts";
import { projects } from "#lib/stores/projects.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import type { CalendarItem } from "./items.ts";

/** The accent's hue, for calendars without a color. */
const DEFAULT_HUE = 258;

/** The hue of a calendar's events. */
export function calendarHue(c: Pick<Calendar, "hue"> | undefined): number {
  return c?.hue ?? DEFAULT_HUE;
}

/** What gives tasks and their blocks their color. */
export type TaskColoring = "priority" | "area" | "project";

export const taskColorings: { value: TaskColoring; label: string }[] = [
  { value: "priority", label: "Priority" },
  { value: "area", label: "Area" },
  { value: "project", label: "Project" },
];

export function parseColoring(raw: string | null): TaskColoring {
  return taskColorings.find((c) => c.value === raw)?.value ?? "priority";
}

/** The hues of the priority flags; a task without a priority has none. */
export const priorityHues: Record<Priority, number | undefined> = {
  high: FLAG_HUE,
  medium: 70,
  low: 258,
  none: undefined,
};

function taskHue(task: Task, by: TaskColoring): number | undefined {
  if (by === "priority") return priorityHues[task.priority];
  if (by === "area") return tagsHue(task.tagIds);
  const project = projects.byId.get(projectOf(task, tasks.byId) ?? "");
  return project && lookHue(project);
}

/**
 * The hue of something on the calendar: events take their calendar's, habit
 * and project blocks their own. Undefined is neutral.
 */
export function itemHue(
  item: CalendarItem,
  by: TaskColoring,
): number | undefined {
  if (item.task) return taskHue(item.task, by);
  if (item.kind === "task") return undefined;
  const look = item.habit ?? item.project;
  return look
    ? lookHue(look)
    : calendarHue(calendars.byId.get(item.entry.calendarId));
}
