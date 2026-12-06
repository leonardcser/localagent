import { goto, pushState, replaceState } from "$app/navigation";
import { page } from "$app/state";
import type { Task } from "#lib/api/types.ts";

/** A property picker of the detail panel that a shortcut can open. */
export type Picker = "date" | "tags" | "repeat" | "reminder" | "link";

/**
 * UI state shared by task lists, the detail panel and the shell: which task
 * is open, the multi-selection and the keyboard cursor. Nothing here is
 * persisted, so the app always reopens on the list, never inside a task.
 * The open task lives in shallow-routing history state: Back closes it.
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
  /** The quick-add field of the current page, if it has one. */
  quickAdd: HTMLInputElement | null = null;

  get openId(): string | null {
    return page.state.taskId ?? null;
  }

  /**
   * Starts a new task: focuses the page's quick add right away (iOS only
   * shows the keyboard for a focus inside the tap), or opens the Inbox's.
   */
  newTask() {
    if (this.quickAdd) {
      this.quickAdd.scrollIntoView({ block: "nearest" });
      this.quickAdd.focus();
      return;
    }
    this.focusNew = true;
    void goto("/inbox");
  }

  /** Opens a task in place (side panel on desktop, sheet on iPhone). */
  open(id: string, picker: Picker | null = null) {
    this.cursor = id;
    this.picker = picker;
    if (this.selected.size > 1 || !this.selected.has(id))
      this.selected = new Set([id]);
    if (this.openId === id) return;
    // Switching tasks replaces the entry; only the first open adds one.
    if (this.openId) replaceState("", { ...page.state, taskId: id });
    else pushState("", { taskId: id, opened: true });
  }

  close() {
    if (!this.openId) return;
    if (page.state.opened) history.back();
    else replaceState("", { ...page.state, taskId: undefined });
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

  /** Ids an action applies to: the selection when the target is part of it. */
  targets(id: string): string[] {
    return this.selected.has(id) && this.selected.size > 1
      ? [...this.selected]
      : [id];
  }
}

export const taskUi = new TaskUi();
