import { reportError } from "#lib/api/client.ts";
import {
  batchCompleteTasks,
  batchDeleteTasks,
  batchUpdateTasks,
  completeTask,
  createTask,
  deleteTask,
  listTasks,
  updateTask,
} from "#lib/api/tasks.ts";
import type { Task, TaskPatch } from "#lib/api/types.ts";
import { dueDay, localDay } from "#lib/domain/dates.ts";
import { inArea } from "#lib/domain/tags.ts";

/** Which tasks a page shows. Set by the route. */
export type TaskScope =
  | { list: "today" | "inbox" | "anytime" | "logbook" }
  | { area: string };

function priorityRank(p?: string): number {
  return p === "high" ? 1 : p === "medium" ? 2 : p === "low" ? 3 : 4;
}

/** Open tasks: dated first (overdue leading), then priority, then title. */
function byDue(a: Task, b: Task): number {
  if (!!a.due !== !!b.due) return a.due ? -1 : 1;
  if (a.due && b.due && a.due !== b.due) return a.due.localeCompare(b.due);
  const p = priorityRank(a.priority) - priorityRank(b.priority);
  if (p) return p;
  return a.title.localeCompare(b.title) || a.order - b.order;
}

const isOpen = (t: Task) => t.status !== "done";

/** All tasks, cached for the whole app and kept live by the shell. */
class Tasks {
  all = $state<Task[]>([]);
  loaded = $state(false);
  scope = $state<TaskScope>({ list: "today" });
  search = $state("");
  filterPriority = $state("");
  selectedId = $state("");
  /** Local "today", refreshed by the shell when the day changes. */
  today = $state(localDay());

  private loading: Promise<void> | null = null;

  get tasks() {
    return this.all;
  }

  allTags = $derived(
    [...new Set(this.all.flatMap((t) => t.tags ?? []))].sort(),
  );

  counts = $derived.by(() => {
    let today = 0;
    let overdue = 0;
    let inbox = 0;
    let anytime = 0;
    let logbook = 0;
    const areas: Record<string, number> = {};
    for (const t of this.all) {
      if (!isOpen(t)) {
        logbook++;
        continue;
      }
      anytime++;
      if (!t.due) inbox++;
      else if (dueDay(t.due) <= this.today) {
        today++;
        if (dueDay(t.due) < this.today) overdue++;
      }
      for (const tag of new Set((t.tags ?? []).flatMap(prefixes)))
        areas[tag] = (areas[tag] ?? 0) + 1;
    }
    return { today, overdue, inbox, anytime, logbook, areas };
  });

  private children = $derived.by(() => {
    const map = new Map<string, Task[]>();
    for (const t of this.all) {
      if (!t.parentId) continue;
      const list = map.get(t.parentId) ?? [];
      list.push(t);
      map.set(t.parentId, list);
    }
    return map;
  });

  private inScope(t: Task): boolean {
    const s = this.scope;
    if ("area" in s) return (t.tags ?? []).some((tag) => inArea(tag, s.area));
    switch (s.list) {
      case "today":
        return !!t.due && dueDay(t.due) <= this.today;
      case "inbox":
        return !t.due;
      case "anytime":
      case "logbook":
        return true;
    }
  }

  get isLogbook() {
    return "list" in this.scope && this.scope.list === "logbook";
  }

  filtered = $derived.by(() => {
    let result = this.all;
    if (this.search) {
      const q = this.search.toLowerCase();
      return result.filter(
        (t) =>
          t.title.toLowerCase().includes(q) ||
          (t.description?.toLowerCase().includes(q) ?? false),
      );
    }
    result = result.filter(
      (t) => (this.isLogbook ? !isOpen(t) : isOpen(t)) && this.inScope(t),
    );
    if (this.filterPriority)
      result = result.filter((t) => (t.priority ?? "") === this.filterPriority);
    return this.isLogbook
      ? [...result].sort((a, b) => (b.doneAtMs ?? 0) - (a.doneAtMs ?? 0))
      : [...result].sort(byDue);
  });

  /** Tasks completed today that belong to this view (shown under the list). */
  completedFiltered = $derived.by(() => {
    if (this.isLogbook || this.search) return [];
    return this.all
      .filter(
        (t) =>
          !isOpen(t) &&
          this.inScope(t) &&
          (!t.doneAtMs || localDay(new Date(t.doneAtMs)) === this.today),
      )
      .sort((a, b) => a.order - b.order);
  });

  topLevelFiltered = $derived(this.filtered.filter((t) => !t.parentId));
  topLevelCompletedFiltered = $derived(
    this.completedFiltered.filter((t) => !t.parentId),
  );

  /** Open tasks with a due date after today, by day. */
  upcoming = $derived.by(() => {
    const days = new Map<string, Task[]>();
    for (const t of this.all) {
      if (!isOpen(t) || !t.due || dueDay(t.due) <= this.today) continue;
      const day = dueDay(t.due);
      const list = days.get(day) ?? [];
      list.push(t);
      days.set(day, list);
    }
    return [...days.entries()]
      .sort(([a], [b]) => a.localeCompare(b))
      .map(([day, list]) => ({ day, tasks: list.sort(byDue) }));
  });

  get hasActiveFilters() {
    return this.filterPriority !== "";
  }

  clearFilters() {
    this.filterPriority = "";
  }

  subtasksOf(id: string): Task[] {
    return [...(this.children.get(id) ?? [])].sort(
      (a, b) => Number(!isOpen(a)) - Number(!isOpen(b)) || a.order - b.order,
    );
  }

  isParent(id: string): boolean {
    return this.children.has(id);
  }

  /** Loads once; pages render from the cache immediately after that. */
  load(): Promise<void> {
    if (this.loaded) {
      void this.fetch();
      return Promise.resolve();
    }
    this.loading ??= this.fetch();
    return this.loading;
  }

  private async fetch() {
    try {
      this.all = await listTasks();
      this.loaded = true;
    } catch (err) {
      this.loading = null;
      reportError(err, "Couldn't load tasks", () => this.load());
    }
  }

  private replace(task: Task) {
    this.all = this.all.map((t) => (t.id === task.id ? task : t));
  }

  async add(task: TaskPatch): Promise<Task | null> {
    try {
      const created = await createTask(task);
      if (!this.all.some((t) => t.id === created.id))
        this.all = [...this.all, created];
      return created;
    } catch (err) {
      reportError(err, "Couldn't add the task", () => this.add(task));
      return null;
    }
  }

  /** Optimistic: the change shows at once and is rolled back on failure. */
  async update(id: string, patch: TaskPatch): Promise<Task | null> {
    const before = this.all.find((t) => t.id === id);
    if (before) this.replace({ ...before, ...stripNulls(patch) });
    try {
      const updated = await updateTask(id, patch);
      this.replace(updated);
      return updated;
    } catch (err) {
      if (before) this.replace(before);
      reportError(err, "Couldn't save the task", () => this.update(id, patch));
      return null;
    }
  }

  async complete(id: string): Promise<Task | null> {
    const before = this.all.find((t) => t.id === id);
    if (before)
      this.replace({ ...before, status: "done", doneAtMs: Date.now() });
    try {
      const done = await completeTask(id);
      this.replace(done);
      // A recurring task spawns its next occurrence on the server.
      if (before?.recurrence) void this.fetch();
      return done;
    } catch (err) {
      if (before) this.replace(before);
      reportError(err, "Couldn't complete the task", () => this.complete(id));
      return null;
    }
  }

  async remove(id: string): Promise<boolean> {
    const before = this.all;
    this.all = this.all.filter((t) => t.id !== id && t.parentId !== id);
    try {
      await deleteTask(id);
      return true;
    } catch (err) {
      this.all = before;
      reportError(err, "Couldn't delete the task", () => this.remove(id));
      return false;
    }
  }

  reorder(id: string, order: number) {
    return this.update(id, { order });
  }

  applyEvent(action: "created" | "updated" | "deleted", task: Task) {
    if (action === "deleted") {
      this.all = this.all.filter(
        (t) => t.id !== task.id && t.parentId !== task.id,
      );
    } else if (this.all.some((t) => t.id === task.id)) {
      this.replace(task);
    } else {
      this.all = [...this.all, task];
    }
  }

  async batchUpdate(ids: string[], patch: TaskPatch) {
    try {
      const res = await batchUpdateTasks(ids, patch);
      const map = new Map(res.updated.map((t) => [t.id, t]));
      this.all = this.all.map((t) => map.get(t.id) ?? t);
    } catch (err) {
      reportError(err, "Couldn't update the tasks");
    }
  }

  async batchComplete(ids: string[]) {
    const before = this.all;
    this.all = this.all.map((t) =>
      ids.includes(t.id) ? { ...t, status: "done", doneAtMs: Date.now() } : t,
    );
    try {
      const res = await batchCompleteTasks(ids);
      const map = new Map(res.completed.map((t) => [t.id, t]));
      this.all = this.all.map((t) => map.get(t.id) ?? t);
    } catch (err) {
      this.all = before;
      reportError(err, "Couldn't complete the tasks");
    }
  }

  async batchDelete(ids: string[]) {
    const before = this.all;
    const set = new Set(ids);
    this.all = this.all.filter((t) => !set.has(t.id));
    try {
      await batchDeleteTasks(ids);
    } catch (err) {
      this.all = before;
      reportError(err, "Couldn't delete the tasks");
    }
  }
}

/** "a::b::c" -> ["a", "a::b", "a::b::c"], for area counts. */
function prefixes(tag: string): string[] {
  const parts = tag.split("::");
  return parts.map((_, i) => parts.slice(0, i + 1).join("::"));
}

function stripNulls(patch: TaskPatch): Partial<Task> {
  const out: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(patch)) out[k] = v ?? undefined;
  return out as Partial<Task>;
}

export const tasks = new Tasks();
