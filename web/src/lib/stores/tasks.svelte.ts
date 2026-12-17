import Check from "@lucide/svelte/icons/check";
import Trash from "@lucide/svelte/icons/trash-2";
import { withoutNulls } from "#lib/api/resource.ts";
import { reportError } from "#lib/api/client.ts";
import {
  batchDeleteTasks,
  batchUpdateTasks,
  listTasks,
  setFocusTarget,
  taskApi,
} from "#lib/api/tasks.ts";
import type { Task, TaskPatch, TaskStatus } from "#lib/api/types.ts";
import { focusOn, maxFocus } from "#lib/domain/day.ts";
import { byRank, lastRank } from "#lib/domain/ordering.ts";
import { projectOf } from "#lib/domain/projects.ts";
import { inToday, isOpen } from "#lib/domain/taskQuery.ts";
import { toasts } from "#lib/ui/toast.svelte.ts";
import { clock } from "./clock.svelte.ts";
import { Creates, newId } from "./creates.ts";
import { projects } from "./projects.svelte.ts";
import { tags } from "./tags.svelte.ts";

/** How long a completed task stays in place before it leaves the list. */
const LINGER_MS = 1200;
/** How long a delete can be undone before it is sent. */
const UNDO_MS = 5000;

const plural = (n: number, word: string) =>
  n === 1 ? `1 ${word}` : `${n} ${word}s`;

/**
 * All tasks, cached for the whole app and kept live by the shell. Every
 * mutation is optimistic: the change shows at once and is rolled back with
 * an error toast if the server refuses it. A new task has its final id from
 * the start; changes to it wait until the server has it.
 */
class Tasks {
  all = $state<Task[]>([]);
  loaded = $state(false);
  /** How many of a day's focus tasks win it; with fewer set, all of them. */
  focusTarget = $state(2);
  /** Just completed tasks that stay visible in their list for a moment. */
  lingering = $state(new Set<string>());

  private loading: Promise<void> | null = null;
  /** Tasks being created; changes to them wait (see Creates). */
  readonly creates = new Creates();
  /** Deleted ids whose server call waits for the undo window. */
  private hidden = new Set<string>();
  private pending = new Set<{
    timer: ReturnType<typeof setTimeout>;
    send: (keepalive: boolean) => void;
  }>();

  byId = $derived(new Map(this.all.map((t) => [t.id, t])));

  /** Open tasks today, in the inbox, per tag (counting nested tags) and per
   * project. */
  counts = $derived.by(() => {
    let today = 0;
    let inbox = 0;
    const byTag: Record<string, number> = {};
    const byProject: Record<string, number> = {};
    for (const t of this.all) {
      if (!isOpen(t)) continue;
      if (inToday(t, clock.today)) today++;
      else if (!dated(t) && !t.parentId) inbox++;
      for (const id of new Set(t.tagIds.flatMap(ancestors)))
        byTag[id] = (byTag[id] ?? 0) + 1;
      const project = projectOf(t, this.byId);
      if (project) byProject[project] = (byProject[project] ?? 0) + 1;
    }
    return { today, inbox, byTag, byProject };
  });

  private children = $derived.by(() => {
    const map = new Map<string, Task[]>();
    for (const t of this.all) {
      if (!t.parentId) continue;
      const list = map.get(t.parentId) ?? [];
      list.push(t);
      map.set(t.parentId, list);
    }
    for (const list of map.values()) list.sort(byRank);
    return map;
  });

  subtasksOf(id: string): Task[] {
    return this.children.get(id) ?? [];
  }

  /** The ranks of a parent's children, or of top-level tasks. */
  siblingRanks(parentId?: string): string[] {
    return this.all.filter((t) => t.parentId === parentId).map((t) => t.rank);
  }

  /** Loads once; pages render from the cache immediately after that. */
  load(): Promise<void> {
    this.loading ??= this.refresh();
    return this.loading;
  }

  async refresh() {
    try {
      const { tasks: list, focusTarget } = await listTasks();
      // Deletes waiting for their undo window stay hidden.
      this.all = list.filter((t) => !this.hidden.has(t.id));
      this.focusTarget = focusTarget;
      this.loaded = true;
    } catch (err) {
      this.loading = null;
      reportError(err, "Couldn't load tasks", () => this.load());
    }
  }

  private patchLocal(ids: Set<string>, fn: (t: Task) => Task) {
    this.all = this.all.map((t) => (ids.has(t.id) ? fn(t) : t));
  }

  private merge(updated: Task[]) {
    const map = new Map(updated.map((t) => [t.id, t]));
    this.all = this.all.map((t) => map.get(t.id) ?? t);
  }

  /**
   * Adds a task. It shows at once under its final id; a subtask of a task
   * still being created is sent after its parent.
   */
  add(patch: TaskPatch): Task {
    const now = Date.now();
    const id = newId();
    const rank =
      patch.rank ?? lastRank(this.siblingRanks(patch.parentId ?? undefined));
    const draft: Task = {
      ...withoutNulls<Task>(patch),
      id,
      rank,
      title: patch.title ?? "",
      status: "todo",
      priority: patch.priority ?? "none",
      reminders: patch.reminders ?? [],
      tagIds: patch.tagIds ?? [],
      postponed: [],
      focus: patch.focus ?? [],
      createdAt: now,
      updatedAt: now,
    };
    this.all = [...this.all, draft];
    void this.creates.track(id, async () => {
      const parent = patch.parentId;
      if (
        (parent && !(await this.creates.ready(parent))) ||
        !(await tags.creates.allReady(patch.tagIds ?? [])) ||
        (patch.projectId && !(await projects.creates.ready(patch.projectId)))
      ) {
        this.drop(id);
        return false;
      }
      try {
        const created = await taskApi.create({ ...patch, id, rank });
        if (this.byId.has(id)) this.merge([created]);
        return true;
      } catch (err) {
        this.drop(id);
        reportError(err, "Couldn't add the task", () => this.add(patch));
        return false;
      }
    });
    return draft;
  }

  /** Forgets a task that never reached the server, with its subtasks. */
  private drop(id: string) {
    this.all = this.all.filter((t) => t.id !== id && t.parentId !== id);
  }

  /** Changes one or more tasks at once. */
  async update(ids: string | string[], patch: TaskPatch): Promise<void> {
    const list = typeof ids === "string" ? [ids] : ids;
    const set = new Set(list);
    const before = this.all;
    this.patchLocal(set, (t) => applyPatch(t, patch));
    if (
      !(await this.creates.allReady(list)) ||
      !(await tags.creates.allReady(patch.tagIds ?? [])) ||
      (patch.projectId && !(await projects.creates.ready(patch.projectId)))
    )
      return;
    try {
      await this.send(list, patch);
    } catch (err) {
      this.all = before;
      reportError(err, "Couldn't save", () => this.update(list, patch));
    }
  }

  private async send(list: string[], patch: TaskPatch) {
    if (list.length === 1) this.merge([await taskApi.update(list[0], patch)]);
    else this.merge((await batchUpdateTasks(list, patch)).updated);
  }

  /** Makes a task one of `day`'s focus tasks, or takes it out. */
  setFocus(id: string, day: string, on: boolean) {
    const task = this.byId.get(id);
    if (!task || task.focus.includes(day) === on) return;
    if (on && focusOn(this.all, day).length >= maxFocus) {
      toasts.show(`A day has at most ${maxFocus} focus tasks`);
      return;
    }
    const focus = on
      ? [...task.focus, day].sort()
      : task.focus.filter((d) => d !== day);
    return this.update(id, { focus });
  }

  async setFocusTarget(target: number) {
    const before = this.focusTarget;
    this.focusTarget = target;
    try {
      await setFocusTarget(target);
    } catch (err) {
      this.focusTarget = before;
      reportError(err, "Couldn't save the focus target");
    }
  }

  /** Completes tasks, keeps them in place briefly and offers Undo. */
  async complete(ids: string | string[]): Promise<void> {
    const list = typeof ids === "string" ? [ids] : ids;
    const set = new Set(list);
    const before = this.all;
    const at = Date.now();
    const recurring = this.all.filter((t) => set.has(t.id) && t.rrule);
    this.patchLocal(set, (t) => applyPatch(t, { status: "done" }, at));
    this.linger(list);
    if (!(await this.creates.allReady(list))) return;
    try {
      await this.send(list, { status: "done" });
    } catch (err) {
      this.all = before;
      reportError(err, "Couldn't complete", () => this.complete(list));
      return;
    }
    toasts.show(
      list.length === 1
        ? (before.find((t) => t.id === list[0])?.title ?? "")
        : plural(list.length, "task"),
      {
        detail: "Done",
        icon: Check,
        color: "var(--color-accent)",
        action: {
          label: "Undo",
          run: () => this.undoComplete(list, recurring, at),
        },
      },
    );
  }

  /** Reopens tasks; a repeating task's spawned next occurrence is removed. */
  private async undoComplete(ids: string[], recurring: Task[], at: number) {
    const spawned = this.all.filter((t) =>
      recurring.some(
        (r) =>
          t.id !== r.id &&
          isOpen(t) &&
          t.title === r.title &&
          t.rrule === r.rrule &&
          t.createdAt >= at - 1000,
      ),
    );
    await this.setStatus(ids, "todo");
    if (spawned.length) await this.removeNow(spawned.map((t) => t.id));
  }

  async setStatus(ids: string | string[], status: TaskStatus) {
    if (status === "done") return this.complete(ids);
    return this.update(ids, { status });
  }

  private linger(ids: string[]) {
    this.lingering = new Set([...this.lingering, ...ids]);
    setTimeout(() => {
      const next = new Set(this.lingering);
      for (const id of ids) next.delete(id);
      this.lingering = next;
    }, LINGER_MS);
  }

  /** Removes tasks (and their subtasks) now; the server call waits for Undo. */
  remove(ids: string | string[]) {
    const list = typeof ids === "string" ? [ids] : ids;
    const set = new Set(list);
    const removed = this.all.filter(
      (t) => set.has(t.id) || (t.parentId && set.has(t.parentId)),
    );
    for (const t of removed) this.hidden.add(t.id);
    const gone = new Set(removed.map((t) => t.id));
    this.all = this.all.filter((t) => !gone.has(t.id));

    const pending = {
      timer: setTimeout(() => send(), UNDO_MS),
      send: (keepalive: boolean) => send(keepalive),
    };
    const send = (keepalive = false) => {
      clearTimeout(pending.timer);
      this.pending.delete(pending);
      void this.removeNow(list, removed, keepalive);
    };
    this.pending.add(pending);

    toasts.show(
      list.length === 1
        ? (removed.find((t) => t.id === list[0])?.title ?? "")
        : plural(list.length, "task"),
      {
        detail: "Deleted",
        icon: Trash,
        action: {
          label: "Undo",
          run: () => {
            clearTimeout(pending.timer);
            this.pending.delete(pending);
            for (const id of gone) this.hidden.delete(id);
            this.all = [...this.all, ...removed];
          },
        },
      },
    );
  }

  /** Sends deletes still inside their undo window (the page is going away). */
  flushDeletes() {
    for (const p of [...this.pending]) p.send(true);
  }

  private async removeNow(
    ids: string[],
    restore: Task[] = [],
    keepalive = false,
  ) {
    const gone = new Set(ids);
    this.all = this.all.filter(
      (t) => !gone.has(t.id) && !gone.has(t.parentId ?? ""),
    );
    try {
      // A task whose create failed is gone already.
      if (!(await this.creates.allReady(ids))) return;
      if (ids.length === 1) await taskApi.remove(ids[0], keepalive);
      else await batchDeleteTasks(ids, keepalive);
    } catch (err) {
      if (restore.length) this.all = [...this.all, ...restore];
      reportError(err, "Couldn't delete");
    } finally {
      for (const t of restore) this.hidden.delete(t.id);
    }
  }

  applyEvent(action: "created" | "updated" | "deleted", task: Task) {
    if (action === "deleted") {
      this.all = this.all.filter(
        (t) => t.id !== task.id && t.parentId !== task.id,
      );
    } else if (this.hidden.has(task.id)) {
      return;
    } else if (this.byId.has(task.id)) {
      this.merge([task]);
    } else {
      this.all = [...this.all, task];
    }
  }
}

/** A tag and the tags it is nested in, for counts that include nested tags. */
function ancestors(id: string): string[] {
  const out: string[] = [];
  for (
    let t = tags.byId.get(id);
    t;
    t = t.parentId ? tags.byId.get(t.parentId) : undefined
  )
    out.push(t.id);
  return out;
}

const dated = (t: Task) =>
  t.dueOn ?? t.dueAt ?? t.deadlineOn ?? t.deadlineAt ?? t.eventId;

/**
 * The task after `patch`, as the server applies it: setting progress puts the
 * task in progress, leaving progress clears it, and closing stamps it.
 */
function applyPatch(task: Task, patch: TaskPatch, at = Date.now()): Task {
  const next: Task = { ...task, ...withoutNulls<Task>(patch), updatedAt: at };
  if (patch.progress != null && patch.status === undefined)
    next.status = "doing";
  if (next.status !== "doing") next.progress = undefined;
  const closed = next.status === "done" || next.status === "cancelled";
  next.closedAt = closed ? (task.closedAt ?? at) : undefined;
  if (patch.eventId === null) next.event = undefined;
  return next;
}

export const tasks = new Tasks();
