import type { Block } from "#lib/api/types.ts";
import type { CalendarView } from "#lib/domain/calendar.ts";
import { localDay } from "#lib/domain/dates.ts";
import { taskUi } from "#lib/features/tasks/taskUi.svelte.ts";
import { blocks } from "#lib/stores/blocks.svelte.ts";
import { toasts } from "#lib/ui/toast.svelte.ts";
import type { ItemKind } from "./items.ts";

/** Something to create, before it has a task. */
export type Draft =
  | { type: "block"; start: number; end: number }
  | { type: "task"; day: string; minutes?: number };

/** What the calendar's editor shows: a block or a draft. Tasks open in the shared task detail. */
export type Selection =
  | { kind: "block"; id: string }
  | { kind: "draft"; draft: Draft };

const VIEW_KEY = "calendar-view";

function storedView(): CalendarView {
  const v =
    typeof localStorage === "undefined" ? null : localStorage.getItem(VIEW_KEY);
  return v === "day" || v === "month" ? v : "week";
}

/**
 * Calendar UI state. It lives for the whole session, so coming back to the
 * calendar shows the same period; only the desktop view is remembered.
 */
class CalendarState {
  #view = $state<CalendarView>(storedView());
  anchor = $state(localDay());
  selection = $state<Selection | null>(null);

  get view() {
    return this.#view;
  }

  set view(v: CalendarView) {
    this.#view = v;
    localStorage.setItem(VIEW_KEY, v);
  }

  select(kind: ItemKind, id: string) {
    if (kind === "task") {
      openTask(id);
      return;
    }
    taskUi.close();
    this.selection = { kind, id };
  }

  draft(draft: Draft) {
    taskUi.close();
    this.selection = { kind: "draft", draft };
  }

  close() {
    this.selection = null;
  }
}

export const calendar = new CalendarState();

/** Opens a task in the shared task detail, in place of the calendar's editor. */
export function openTask(id: string) {
  calendar.close();
  taskUi.open(id);
}

/** Deletes a block, with Undo in the toast. */
export async function removeBlock(b: Block) {
  if (calendar.selection?.kind === "block" && calendar.selection.id === b.id)
    calendar.close();
  if (!(await blocks.remove(b.id))) return;
  toasts.show("Time block deleted", {
    action: {
      label: "Undo",
      run: () =>
        void blocks.add({
          taskId: b.taskId,
          startAtMs: b.startAtMs,
          endAtMs: b.endAtMs,
          note: b.note,
        }),
    },
  });
}
