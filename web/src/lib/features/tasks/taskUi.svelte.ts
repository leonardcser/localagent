import { goto } from "$app/navigation";
import { page } from "$app/state";
import type { Task } from "#lib/api/types.ts";

/** A property picker of the detail panel that a shortcut can open. */
export type Picker =
  | "date"
  | "deadline"
  | "tags"
  | "repeat"
  | "reminder"
  | "link";

const EXPANDED_KEY = "tasks-expanded";

/**
 * UI state shared by task lists, the detail panel and the shell: which task
 * is open, the multi-selection, the keyboard cursor and which rows show their
 * subtasks. Only the last is remembered, so the app always reopens on the
 * list, never inside a task. The open task lives in shallow-routing history
 * state: Back closes it.
 */

class TaskUi {
  /** Rows selected for batch actions. */
  selected = $state(new Set<string>());
  /** Keyboard cursor and range-selection anchor. */
  cursor = $state<string | null>(null);
  /** The picker the detail panel should open next. */
  picker = $state<Picker | null>(null);
  /** Set to focus the quick-add field of the current page. */
  focusNew = $state(false);
  /** How the current page starts a new task (its quick add, a calendar draft). */
  startNew: (() => void) | null = null;
  /** Rows that show their subtasks under them. */
  expanded = $state(
    new Set<string>(
      typeof localStorage === "undefined"
        ? []
        : JSON.parse(localStorage.getItem(EXPANDED_KEY) ?? "[]"),
    ),
  );
  /**
   * The task whose history entry is being popped. Back is asynchronous: until
   * it lands, the task counts as closed, so a second close cannot pop the
   * page under it too.
   */
  private closing = $state<string | null>(null);

  constructor() {
    // Once Back has landed (the router applies the state first), Forward may
    // bring the task back.
    if (typeof window !== "undefined")
      addEventListener("popstate", () =>
        setTimeout(() => (this.closing = null)),
      );
  }

  get openId(): string | null {
    const id = page.state.taskId ?? null;
    return id === this.closing ? null : id;
  }

  /**
   * Starts a new task on the current page right away (iOS only shows the
   * keyboard for a focus inside the tap), or in the Inbox's quick add.
   */
  newTask() {
    if (this.startNew) {
      this.startNew();
      return;
    }
    this.focusNew = true;
    void goto("/inbox");
  }

  /** Opens a task in place (side panel on desktop, sheet on iPhone). */
  async open(id: string, picker: Picker | null = null) {
    this.closing = null;
    this.cursor = id;
    this.picker = picker;
    if (this.selected.size > 1 || !this.selected.has(id))
      this.selected = new Set([id]);
    if (this.openId === id) return;
    // Switching tasks replaces the entry; only the first open adds one.
    if (this.openId) await setState({ ...page.state, taskId: id }, true);
    else await setState({ taskId: id, opened: true }, false);
  }

  close() {
    const id = this.openId;
    if (!id) return;
    if (page.state.opened) {
      this.closing = id;
      history.back();
    } else void setState({ ...page.state, taskId: undefined }, true);
  }

  /** Plain click: cursor, single selection, open. */
  click(task: Task, e: MouseEvent | KeyboardEvent, rows: Task[]) {
    if (e.shiftKey && this.cursor) {
      this.selectRange(this.cursor, task.id, rows);
      return;
    }
    if (e.metaKey || e.ctrlKey) {
      this.toggle(task.id);
      return;
    }
    this.open(task.id);
  }

  toggle(id: string) {
    const next = new Set(this.selected);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    this.selected = next;
    this.cursor = id;
    if (next.size !== 1) this.close();
  }

  selectRange(from: string, to: string, rows: Task[]) {
    const a = rows.findIndex((t) => t.id === from);
    const b = rows.findIndex((t) => t.id === to);
    if (a < 0 || b < 0) return;
    const [lo, hi] = a < b ? [a, b] : [b, a];
    this.selected = new Set(rows.slice(lo, hi + 1).map((t) => t.id));
    this.close();
  }

  clear() {
    this.selected = new Set();
  }

  setExpanded(id: string, on: boolean) {
    if (this.expanded.has(id) === on) return;
    const next = new Set(this.expanded);
    if (on) next.add(id);
    else next.delete(id);
    this.expanded = next;
    if (next.size)
      localStorage.setItem(EXPANDED_KEY, JSON.stringify([...next]));
    else localStorage.removeItem(EXPANDED_KEY);
  }

  /** Ids an action applies to: the selection when the target is part of it. */
  targets(id: string): string[] {
    return this.selected.has(id) && this.selected.size > 1
      ? [...this.selected]
      : [id];
  }
}

/** Changes `page.state` in place, adding a history entry unless `replace`. */
function setState(state: App.PageState, replace: boolean) {
  return goto(page.url.href, { shallow: true, replace, state });
}

export const taskUi = new TaskUi();
