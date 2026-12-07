import { goto } from "$app/navigation";
import type { Block, Task } from "#lib/api/types.ts";
import {
  atMinutes,
  type CalendarView,
  parseMinutes,
} from "#lib/domain/calendar.ts";
import { dueDay, dueTime, localDay } from "#lib/domain/dates.ts";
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
const ALL_DAY_KEY = "calendar-all-day-rows";

function storedView(): CalendarView {
  const v =
    typeof localStorage === "undefined" ? null : localStorage.getItem(VIEW_KEY);
  return v === "day" || v === "month" ? v : "week";
}

function storedAllDayRows(): number {
  const n =
    typeof localStorage === "undefined"
      ? Number.NaN
      : Number(localStorage.getItem(ALL_DAY_KEY));
  return Number.isInteger(n) && n > 0 ? n : 3;
}

/**
 * Calendar UI state. It lives for the whole session, so coming back to the
 * calendar shows the same period. The desktop view and the height of the
 * all-day section are remembered.
 */
class CalendarState {
  #view = $state<CalendarView>(storedView());
  #allDayRows = $state(storedAllDayRows());
  anchor = $state(localDay());
  selection = $state<Selection | null>(null);

  get view() {
    return this.#view;
  }

  set view(v: CalendarView) {
    this.#view = v;
    localStorage.setItem(VIEW_KEY, v);
  }

  /** Rows of all-day items shown before "N more". */
  get allDayRows() {
    return this.#allDayRows;
  }

  set allDayRows(n: number) {
    this.#allDayRows = n;
    localStorage.setItem(ALL_DAY_KEY, String(n));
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

/**
 * Plans an hour for a task: at its due time, else at the next quarter hour
 * today (or 09:00 on a future due day), then shows the block in the calendar
 * so it can be moved or resized.
 */
export async function addBlockFor(task: Task) {
  const today = localDay();
  const dueOn = task.due ? dueDay(task.due) : "";
  const day = dueOn > today ? dueOn : today;
  const time = task.due && dueOn >= today ? dueTime(task.due) : undefined;
  const timed = time ? parseMinutes(time) : null;
  const now = new Date();
  const next = Math.ceil((now.getHours() * 60 + now.getMinutes()) / 15) * 15;
  const minutes = timed ?? (day === today ? Math.min(next, 23 * 60) : 9 * 60);
  const block = blocks.add({
    taskId: task.id,
    startAtMs: atMinutes(day, minutes),
    endAtMs: atMinutes(day, minutes + 60),
  });
  calendar.anchor = day;
  await goto("/calendar");
  calendar.select("block", block.id);
}
