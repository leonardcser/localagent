// Task actions shared by rows, menus, the batch bar, the detail panel and
// keyboard shortcuts. Each takes the ids it applies to.

import type { Task, TaskPatch } from "#lib/api/types.ts";
import { dueDay, withDay } from "#lib/domain/dates.ts";
import { type RuleCompare, reorder } from "#lib/domain/ordering.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";

const pick = (ids: string[]) =>
  ids.map((id) => tasks.byId.get(id)).filter((t): t is Task => !!t);

/** Completes open tasks, or reopens them when all are done. */
export function toggleDone(ids: string[]) {
  const list = pick(ids);
  if (list.length && list.every((t) => t.status === "done"))
    return tasks.setStatus(ids, "todo");
  return tasks.complete(
    list.filter((t) => t.status !== "done").map((t) => t.id),
  );
}

/** Flags the tasks, or unflags them when all are flagged. */
export function toggleFlag(ids: string[]) {
  const all = pick(ids).every((t) => t.flagged);
  return tasks.update(ids, { flagged: !all });
}

/** Sets the due day (keeping a time of day); null clears the date. */
export function setDue(ids: string[], day: string | null) {
  if (day === null) return tasks.update(ids, { due: null, reminders: null });
  const list = pick(ids);
  if (list.length === 1)
    return tasks.update(ids, { due: withDay(list[0].due, day) });
  return tasks.update(ids, { due: day });
}

/** Sets the time of day ("09:30") on a dated task; null keeps only the day. */
export function setTime(id: string, time: string | null) {
  const due = tasks.byId.get(id)?.due;
  if (!due) return;
  return tasks.update(id, {
    due: time ? `${dueDay(due)}T${time}` : dueDay(due),
  });
}

/** Adds the tag to every task, or removes it when all have it. */
export function toggleTag(ids: string[], tag: string) {
  const list = pick(ids);
  const all = list.every((t) => t.tags?.includes(tag));
  return Promise.all(
    list.map((t) => {
      const tags = t.tags ?? [];
      const next = all
        ? tags.filter((x) => x !== tag)
        : tags.includes(tag)
          ? tags
          : [...tags, tag];
      return next === tags ? undefined : tasks.update(t.id, { tags: next });
    }),
  );
}

export function setStatus(ids: string[], status: Task["status"]) {
  return tasks.setStatus(ids, status);
}

/** Sets how far along the tasks are, which puts them in progress. */
export function setProgress(ids: string[], progress: number | null) {
  return tasks.update(ids, { progress });
}

/**
 * Moves a task to `index` of `list` (the view's rows without it), among the
 * rows `rules` rank equal to it. `patch` rides along (a board column's status).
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
  const updates = reorder(list, { ...task, ...patch } as Task, index, rules);
  const own = updates.find((u) => u.id === id);
  if (own || Object.keys(patch).length)
    void tasks.update(id, { ...patch, ...(own && { order: own.order }) });
  for (const u of updates)
    if (u.id !== id) void tasks.update(u.id, { order: u.order });
}

export function remove(ids: string[]) {
  tasks.remove(ids);
}

export const statusLabels: Record<Task["status"], string> = {
  todo: "To do",
  doing: "In progress",
  done: "Done",
};
