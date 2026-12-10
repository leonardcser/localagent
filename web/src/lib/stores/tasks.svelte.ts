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
import { byOrder } from "#lib/domain/ordering.ts";
import { isOpen } from "#lib/domain/taskQuery.ts";
import { toasts } from "#lib/ui/toast.svelte.ts";
import { Creates, newId } from "./creates.ts";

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
  /** Local "today", refreshed by the shell when the day changes. */
  today = $state(localDay());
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

  allTags = $derived(
    [...new Set(this.all.flatMap((t) => t.tags ?? []))].sort(),
  );

  counts = $derived.by(() => {
    let today = 0;
    let inbox = 0;
    const areas: Record<string, number> = {};
    for (const t of this.all) {
      if (!isOpen(t)) continue;
      if (!t.due) {
        if (!t.parentId) inbox++;
      } else if (dueDay(t.due) <= this.today) today++;
      for (const tag of new Set((t.tags ?? []).flatMap(prefixes)))
        areas[tag] = (areas[tag] ?? 0) + 1;
    }
    return { today, inbox, areas };
  });

  private children = $derived.by(() => {
    const map = new Map<string, Task[]>();
    for (const t of this.all) {
      if (!t.parentId) continue;
      const list = map.get(t.parentId) ?? [];
      list.push(t);
      map.set(t.parentId, list);
    }
    for (const list of map.values()) list.sort(byOrder);
    return map;
  });

  subtasksOf(id: string): Task[] {
    return this.children.get(id) ?? [];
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
      const list = await listTasks();
      // Deletes waiting for their undo window stay hidden.
      this.all = list.filter((t) => !this.hidden.has(t.id));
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
    const draft: Task = {
      ...(stripNulls(patch) as Partial<Task>),
      id,
      title: patch.title ?? "",
      status: "todo",
      flagged: patch.flagged ?? false,
      // The server appends new tasks the same way.
      order: Math.max(0, ...this.all.map((t) => t.order)) + 1,
      createdAtMs: now,
      updatedAtMs: now,
    };
    this.all = [...this.all, draft];
    void this.creates.track(id, async () => {
      const parent = patch.parentId;
      if (parent && !(await this.creates.ready(parent))) {
        this.drop(id);
        return false;
      }
      try {
        const created = await createTask({
          status: "todo",
          ...patch,
          id,
          createdAtMs: now,
        });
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
    if (!(await this.creates.allReady(list))) return;
    try {
      if (list.length === 1) this.merge([await updateTask(list[0], patch)]);
      else this.merge((await batchUpdateTasks(list, patch)).updated);
    } catch (err) {
      this.all = before;
      reportError(err, "Couldn't save", () => this.update(list, patch));
    }
  }

  /** Completes tasks, keeps them in place briefly and offers Undo. */
  async complete(ids: string | string[]): Promise<void> {
    const list = typeof ids === "string" ? [ids] : ids;
    const set = new Set(list);
    const before = this.all;
    const at = Date.now();
    const recurring = this.all.filter((t) => set.has(t.id) && t.recurrence);
    this.patchLocal(set, (t) => ({
      ...t,
      status: "done",
      progress: undefined,
      doneAtMs: at,
    }));
    this.linger(list);
    if (!(await this.creates.allReady(list))) return;
    try {
      if (list.length === 1) this.merge([await completeTask(list[0])]);
      else this.merge((await batchCompleteTasks(list)).completed);
    } catch (err) {
      this.all = before;
      reportError(err, "Couldn't complete", () => this.complete(list));
      return;
    }
    toasts.show(
      list.length === 1
        ? `Completed "${truncate(before.find((t) => t.id === list[0])?.title ?? "")}"`
        : `Completed ${plural(list.length, "task")}`,
      {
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
          t.recurrence === r.recurrence &&
          t.createdAtMs >= at - 1000,
      ),
    );
    await this.setStatus(ids, "todo");
    if (spawned.length) await this.removeNow(spawned.map((t) => t.id));
  }

  async setStatus(ids: string | string[], status: Task["status"]) {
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

    const title = removed.find((t) => t.id === list[0])?.title ?? "";
    toasts.show(
      list.length === 1
        ? `Deleted "${truncate(title)}"`
        : `Deleted ${plural(list.length, "task")}`,
      {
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
      if (ids.length === 1) await deleteTask(ids[0], keepalive);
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

function truncate(s: string, n = 32): string {
  return s.length > n ? `${s.slice(0, n - 1)}…` : s;
}

/** "a::b::c" -> ["a", "a::b", "a::b::c"], for area counts. */
function prefixes(tag: string): string[] {
  const parts = tag.split("::");
  return parts.map((_, i) => parts.slice(0, i + 1).join("::"));
}

/**
 * The task after `patch`, as the server applies it: setting progress puts the
 * task in progress, and leaving progress clears it.
 */
function applyPatch(task: Task, patch: TaskPatch): Task {
  const next = { ...task, ...stripNulls(patch) };
  if (patch.progress != null && patch.status === undefined)
    next.status = "doing";
  if (next.status !== "doing") next.progress = undefined;
  return next;
}

function stripNulls(patch: TaskPatch): Partial<Task> {
  const out: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(patch)) out[k] = v ?? undefined;
  return out as Partial<Task>;
}

export const tasks = new Tasks();
