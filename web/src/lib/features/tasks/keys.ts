// Keyboard shortcuts inside task lists. Installed by the list on the window
// so they work wherever focus is, except while typing.

import type { Task } from "#lib/api/types.ts";
import { matchesChord } from "#lib/ui/keys.ts";
import {
  remove,
  setDue,
  setStatus,
  toggleDone,
  toggleFlag,
} from "./actions.ts";
import { taskUi } from "./taskUi.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";

/** Shown in the "?" sheet. */
export const listShortcuts: [string, string][] = [
  ["j", "Next task"],
  ["k", "Previous task"],
  ["shift+j", "Extend selection"],
  ["mod+up", "Move up"],
  ["mod+down", "Move down"],
  ["enter", "Open task"],
  ["x", "Toggle selection"],
  ["mod+a", "Select all"],
  ["mod+enter", "Complete"],
  ["f", "Flag"],
  ["s", "Mark in progress"],
  ["t", "Move to today"],
  ["d", "Schedule"],
  ["#", "Edit tags"],
  ["mod+backspace", "Delete"],
  ["esc", "Close or clear selection"],
];

function typing(e: KeyboardEvent): boolean {
  const el = e.target as HTMLElement | null;
  return (
    !!el &&
    (el.isContentEditable ||
      ["INPUT", "TEXTAREA", "SELECT"].includes(el.tagName))
  );
}

/** Ignore keys while a menu, popover or dialog has focus. */
function inOverlay(e: KeyboardEvent): boolean {
  const el = e.target;
  return (
    el instanceof Element &&
    !!el.closest(
      "[role=menu],[role=dialog],[data-popover-content],[data-dialog-content]",
    )
  );
}

/**
 * `nudge` moves a row one step among its equals (mod+up/down), where the
 * view allows reordering.
 */
export function listKeys(
  e: KeyboardEvent,
  rows: Task[],
  nudge?: (id: string, step: 1 | -1) => void,
) {
  if (e.defaultPrevented || typing(e) || inOverlay(e)) return;
  const ids = taskUi.selected.size ? [...taskUi.selected] : [];

  if (matchesChord(e, "mod+arrowup") || matchesChord(e, "mod+arrowdown")) {
    e.preventDefault();
    if (nudge && taskUi.cursor)
      nudge(taskUi.cursor, e.key === "ArrowUp" ? -1 : 1);
    return;
  }

  // With a task open, Esc belongs to the detail (TaskDetailHost).
  if (e.key === "Escape") {
    if (taskUi.openId || !ids.length) return;
    e.preventDefault();
    taskUi.clear();
    return;
  }

  if (matchesChord(e, "mod+a")) {
    e.preventDefault();
    taskUi.selected = new Set(rows.map((t) => t.id));
    taskUi.close();
    return;
  }
  if (matchesChord(e, "mod+enter")) {
    if (!ids.length) return;
    e.preventDefault();
    void toggleDone(ids);
    return;
  }
  if (matchesChord(e, "mod+backspace") || (e.key === "Delete" && !e.metaKey)) {
    if (!ids.length) return;
    e.preventDefault();
    if (taskUi.openId && ids.includes(taskUi.openId)) taskUi.close();
    remove(ids);
    taskUi.clear();
    return;
  }
  if (e.metaKey || e.ctrlKey || e.altKey) return;

  const key = e.key.toLowerCase();
  if (
    key === "j" ||
    key === "k" ||
    e.key === "ArrowDown" ||
    e.key === "ArrowUp"
  ) {
    e.preventDefault();
    move(rows, key === "j" || e.key === "ArrowDown" ? 1 : -1, e.shiftKey);
    return;
  }
  const cursor =
    taskUi.cursor && rows.some((t) => t.id === taskUi.cursor)
      ? taskUi.cursor
      : null;
  switch (e.key) {
    case "Enter":
    case "o":
      if (!cursor) return;
      e.preventDefault();
      taskUi.open(cursor);
      return;
    case "x":
      if (!cursor) return;
      e.preventDefault();
      taskUi.toggle(cursor);
      return;
    case "f":
      if (!ids.length) return;
      e.preventDefault();
      void toggleFlag(ids);
      return;
    case "s": {
      if (!ids.length) return;
      e.preventDefault();
      const all = ids.every((id) => tasks.byId.get(id)?.status === "doing");
      void setStatus(ids, all ? "todo" : "doing");
      return;
    }
    case "t":
      if (!ids.length) return;
      e.preventDefault();
      void setDue(ids, tasks.today);
      return;
    case "d":
    case "#":
      if (!cursor || ids.length > 1) return;
      e.preventDefault();
      taskUi.open(cursor, e.key === "d" ? "date" : "tags");
      return;
  }
}

function move(rows: Task[], step: 1 | -1, extend: boolean) {
  if (!rows.length) return;
  const i = rows.findIndex((t) => t.id === taskUi.cursor);
  const next =
    rows[
      i < 0
        ? step > 0
          ? 0
          : rows.length - 1
        : Math.max(0, Math.min(rows.length - 1, i + step))
    ];
  if (extend && taskUi.cursor) {
    const set = new Set(taskUi.selected);
    set.add(taskUi.cursor);
    set.add(next.id);
    taskUi.selected = set;
    taskUi.cursor = next.id;
    taskUi.close();
  } else if (taskUi.openId) {
    taskUi.open(next.id);
  } else {
    taskUi.cursor = next.id;
    taskUi.selected = new Set([next.id]);
  }
  document
    .querySelector(`[data-task-id="${CSS.escape(next.id)}"]`)
    ?.scrollIntoView({ block: "nearest" });
}
