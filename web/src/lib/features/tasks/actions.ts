// Task actions shared by rows, menus, the batch bar, the detail panel and
// keyboard shortcuts. Each takes the ids it applies to.

import { withoutNulls } from "#lib/api/resource.ts";
import type { Priority, Task, TaskPatch, TaskStatus } from "#lib/api/types.ts";
import { dueDay, withDay } from "#lib/domain/dates.ts";
import { type RuleCompare, reorder } from "#lib/domain/ordering.ts";
import { deadlineFields, dueFields, dueOf } from "#lib/domain/taskDates.ts";
import { tags } from "#lib/stores/tags.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";

const pick = (ids: string[]) =>
  ids.map((id) => tasks.byId.get(id)).filter((t): t is Task => !!t);

/** A task as it will be after `patch` (null clears a field). */
export function patched(task: Task, patch: TaskPatch): Task {
  return { ...task, ...withoutNulls<Task>(patch) };
}

const closed = (t: Task) => t.status === "done" || t.status === "cancelled";

/** Completes open tasks, or reopens them when all are closed. */
export function toggleDone(ids: string[]) {
  const list = pick(ids);
  if (list.length && list.every(closed)) return tasks.setStatus(ids, "todo");
  return tasks.complete(list.filter((t) => !closed(t)).map((t) => t.id));
}

/** Cancels tasks: closed without being done. A repeating one moves on. */
export function cancel(ids: string[]) {
  return tasks.setStatus(ids, "cancelled");
}

export function setPriority(ids: string[], priority: Priority) {
  return tasks.update(ids, { priority });
}

/** Sets a deadline day or local time; null clears it (and an event link). */
export function setDeadline(ids: string[], value: string | null) {
  return tasks.update(ids, deadlineFields(value ?? undefined));
}

/** Ties the deadline to the start of a calendar event. */
export function setDeadlineEvent(ids: string[], eventId: string) {
  return tasks.update(ids, { ...deadlineFields(), eventId });
}

/** Sets the due day (keeping a time of day); null clears the date. */
export function setDue(ids: string[], day: string | null) {
  if (day === null)
    return tasks.update(ids, {
      ...dueFields(),
      reminders: [],
      rrule: null,
      repeatFrom: null,
    });
  const list = pick(ids);
  if (list.length === 1)
    return tasks.update(ids, dueFields(withDay(dueOf(list[0]), day)));
  return tasks.update(ids, dueFields(day));
}

/** Sets the time of day ("09:30") on a dated task; null keeps only the day. */
export function setTime(id: string, time: string | null) {
  const task = tasks.byId.get(id);
  const due = task && dueOf(task);
  if (!due) return;
  // Minute offsets make no sense for a day; whole days carry over.
  const reminders = time
    ? task.reminders
    : task.reminders.filter((m) => m === 0 || m % 1440 === 0);
  return tasks.update(id, {
    ...dueFields(time ? `${dueDay(due)}T${time}` : dueDay(due)),
    reminders,
  });
}

/** Adds the tag to every task, or removes it when all have it. */
export function toggleTag(ids: string[], tagId: string) {
  const list = pick(ids);
  const all = list.every((t) => t.tagIds.includes(tagId));
  return Promise.all(
    list.map((t) => {
      const next = all
        ? t.tagIds.filter((x) => x !== tagId)
        : t.tagIds.includes(tagId)
          ? t.tagIds
          : [...t.tagIds, tagId];
      return next === t.tagIds
        ? undefined
        : tasks.update(t.id, { tagIds: next });
    }),
  );
}

/** Toggles a tag by path, creating it first if needed. */
export function toggleTagPath(ids: string[], path: string) {
  const [id] = tags.ensure([path]);
  return toggleTag(ids, id);
}

export function setStatus(ids: string[], status: TaskStatus) {
  return tasks.setStatus(ids, status);
}

/** Sets how far along the tasks are, which puts them in progress. */
export function setProgress(ids: string[], progress: number | null) {
  return tasks.update(ids, { progress });
}

/**
 * Moves a task to `index` of `list` (the view's rows without it), among the
 * rows `rules` rank equal to it. `patch` rides along (a board column's status,
 * a day group's date).
 */
export function moveTo(
  list: Task[],
  id: string,
  index: number,
  rules: RuleCompare,
  patch: TaskPatch = {},
) {
  const task = tasks.byId.get(id);
  if (!task) return;
  // The task ranks among its new neighbors as it will be after the patch.
  const rank = reorder(
    list,
    patched(task, patch),
    index,
    rules,
    tasks.siblingRanks(task.parentId),
  );
  if (rank || Object.keys(patch).length)
    void tasks.update(id, { ...patch, ...(rank && { rank }) });
}

export function remove(ids: string[]) {
  tasks.remove(ids);
}

export const statusLabels: Record<TaskStatus, string> = {
  todo: "To do",
  doing: "In progress",
  done: "Done",
  cancelled: "Cancelled",
};
