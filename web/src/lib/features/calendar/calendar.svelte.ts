import Trash from "@lucide/svelte/icons/trash-2";
import { goto } from "$app/navigation";
import type {
  Entry,
  EntryPatch,
  Habit,
  Occurrence,
  Override,
  Task,
} from "#lib/api/types.ts";
import {
  atMinutes,
  type CalendarView,
  parseMinutes,
} from "#lib/domain/calendar.ts";
import {
  addDays,
  daysBetween,
  dueDay,
  dueTime,
  localDay,
} from "#lib/domain/dates.ts";
import { dueOf } from "#lib/domain/taskDates.ts";
import { taskUi } from "#lib/features/tasks/taskUi.svelte.ts";
import { entries } from "#lib/stores/entries.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import { toasts } from "#lib/ui/toast.svelte.ts";
import { parseColoring, type TaskColoring } from "./calendarColor.ts";
import { CalendarDraft, type Slot, type Span } from "./draft.svelte.ts";
import {
  type CalendarFilter,
  defaultFilter,
  isDefaultFilter,
  parseFilter,
} from "./filter.ts";
import type { EntryItem, Owner } from "./items.ts";

/**
 * What the calendar's editor shows: an occurrence of an entry or a draft.
 * Tasks open in the shared task detail.
 */
export type Selection =
  | { kind: "entry"; id: string; recurrenceId?: string }
  | { kind: "draft"; draft: CalendarDraft };

/** Which occurrences of a series a change applies to. */
export type Scope = "this" | "all";

const VIEW_KEY = "calendar-view";
const ALL_DAY_KEY = "calendar-all-day-rows";
const FILTER_KEY = "calendar-filter";
const COLORING_KEY = "calendar-coloring";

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
 * calendar shows the same period. The desktop view, the filter, the coloring
 * and the height of the all-day section are remembered.
 */
class CalendarState {
  #view = $state<CalendarView>(storedView());
  #allDayRows = $state(storedAllDayRows());
  #filter = $state<CalendarFilter>(
    typeof localStorage === "undefined"
      ? { ...defaultFilter }
      : parseFilter(localStorage.getItem(FILTER_KEY)),
  );
  #coloring = $state<TaskColoring>(
    parseColoring(
      typeof localStorage === "undefined"
        ? null
        : localStorage.getItem(COLORING_KEY),
    ),
  );
  anchor = $state(localDay());
  selection = $state<Selection | null>(null);
  /** A change to a repeating entry waiting for "This event" or "All events". */
  asking = $state<{
    verb: string;
    answer: (scope: Scope | null) => void;
  } | null>(null);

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

  get filter() {
    return this.#filter;
  }

  set filter(f: CalendarFilter) {
    this.#filter = f;
    if (isDefaultFilter(f)) localStorage.removeItem(FILTER_KEY);
    else localStorage.setItem(FILTER_KEY, JSON.stringify(f));
  }

  /** What gives tasks and their blocks their color. */
  get coloring() {
    return this.#coloring;
  }

  set coloring(c: TaskColoring) {
    this.#coloring = c;
    localStorage.setItem(COLORING_KEY, c);
  }

  selectTask(id: string) {
    void openTask(id);
  }

  selectEntry(o: Pick<Occurrence, "entryId" | "recurrenceId">) {
    taskUi.close();
    this.selection = {
      kind: "entry",
      id: o.entryId,
      recurrenceId: o.recurrenceId,
    };
  }

  draft(slot: Slot) {
    taskUi.close();
    this.selection = { kind: "draft", draft: new CalendarDraft(slot) };
  }

  close() {
    this.selection = null;
  }

  /** Asks whether to change one occurrence or the whole series. */
  ask(verb: string): Promise<Scope | null> {
    this.asking?.answer(null);
    return new Promise((resolve) => {
      this.asking = {
        verb,
        answer: (scope) => {
          this.asking = null;
          resolve(scope);
        },
      };
    });
  }
}

export const calendar = new CalendarState();

/**
 * Opens a task in the shared task detail, in place of the calendar's editor.
 * The editor closes once the task is in, so the drawer never shuts in between.
 */
export async function openTask(id: string) {
  await taskUi.open(id);
  calendar.close();
}

/** The change already made to one occurrence, without its id. */
export function overrideOf(
  entry: Entry,
  recurrenceId: string,
): Omit<Override, "recurrenceId"> {
  const found = entry.overrides?.find((o) => o.recurrenceId === recurrenceId);
  if (!found) return {};
  const { recurrenceId: _, ...change } = found;
  return change;
}

/** The span of an occurrence as saved. */
export function spanOf(o: Occurrence): Span {
  return o.startOn && o.endOn
    ? { startOn: o.startOn, endOn: o.endOn }
    : { startAt: o.start, endAt: o.end };
}

/** The device's time zone, which timed series repeat in. */
export function localZone(): string {
  return Intl.DateTimeFormat().resolvedOptions().timeZone;
}

/** The span of an entry, the first occurrence of a series. */
export function entrySpan(e: Entry): Span {
  return e.startOn && e.endOn
    ? { startOn: e.startOn, endOn: e.endOn }
    : { startAt: e.startAt ?? 0, endAt: e.endAt ?? 0 };
}

/** A span as a change, clearing the other kind of span. */
export function spanChange(to: Span): Omit<Override, "recurrenceId"> {
  return "startOn" in to
    ? {
        startOn: to.startOn,
        endOn: to.endOn,
        startAt: undefined,
        endAt: undefined,
      }
    : {
        startAt: to.startAt,
        endAt: to.endAt,
        startOn: undefined,
        endOn: undefined,
      };
}

/** Whether two spans are the same. */
export function sameSpan(a: Span, b: Span): boolean {
  return "startOn" in a
    ? "startOn" in b && a.startOn === b.startOn && a.endOn === b.endOn
    : "startAt" in b && a.startAt === b.startAt && a.endAt === b.endAt;
}

/** The series' own span moved as far as one of its occurrences was moved. */
function shiftSeries(entry: Entry, o: Occurrence, to: Span): EntryPatch {
  if ("startOn" in to && entry.startOn && entry.endOn && o.startOn && o.endOn)
    return {
      startOn: addDays(entry.startOn, daysBetween(o.startOn, to.startOn)),
      endOn: addDays(entry.endOn, daysBetween(o.endOn, to.endOn)),
    };
  if (
    "startAt" in to &&
    entry.startAt !== undefined &&
    entry.endAt !== undefined
  )
    return {
      startAt: entry.startAt + (to.startAt - o.start),
      endAt: entry.endAt + (to.endAt - o.end),
    };
  // Switching between all day and timed starts the series on that occurrence.
  return to;
}

/**
 * Applies a change to the occurrence of `item`: to the entry itself when it
 * doesn't repeat, else to this occurrence or the whole series, as asked.
 * `series` is the same change for the whole series.
 */
export async function changeOccurrence(
  item: Pick<EntryItem, "entry" | "occurrence">,
  verb: string,
  one: Omit<Override, "recurrenceId">,
  series: EntryPatch,
): Promise<boolean> {
  const { entry, occurrence: o } = item;
  if (!entry.rrule || !o.recurrenceId) {
    return !!(await entries.update(entry.id, series));
  }
  const scope = await calendar.ask(verb);
  if (scope === "this")
    return entries.setOccurrence(entry.id, o.recurrenceId, {
      ...overrideOf(entry, o.recurrenceId),
      ...one,
    });
  if (scope === "all") return !!(await entries.update(entry.id, series));
  return false;
}

/** Moves or resizes an occurrence to a new span. */
export function moveOccurrence(item: EntryItem, to: Span) {
  const series = item.entry.rrule
    ? shiftSeries(item.entry, item.occurrence, to)
    : to;
  return changeOccurrence(item, "Move", spanChange(to), series);
}

/** Copies an occurrence to the same time, on its own, and opens the copy. */
export function duplicateOccurrence({
  entry,
  occurrence: o,
}: Pick<EntryItem, "entry" | "occurrence">) {
  const copy = entries.add({
    ...spanOf(o),
    calendarId: entry.calendarId,
    taskId: entry.taskId,
    habitId: entry.habitId,
    projectId: entry.projectId,
    title: entry.title && o.title,
    notes: o.notes,
    location: o.location,
    status: entry.status,
    busy: entry.busy,
    reminders: entry.reminders,
    tagIds: entry.tagIds,
  });
  calendar.selectEntry({ entryId: copy.id });
}

/** Deletes an entry or one occurrence of a series, with Undo in the toast. */
export async function removeOccurrence(
  item: Pick<EntryItem, "entry" | "occurrence">,
) {
  const { entry, occurrence: o } = item;
  const label = entry.title ? "Event" : "Time block";
  const scope =
    entry.rrule && o.recurrenceId ? await calendar.ask("Delete") : "all";
  if (!scope) return;
  if (
    calendar.selection?.kind === "entry" &&
    calendar.selection.id === entry.id
  )
    calendar.close();
  if (scope === "this" && o.recurrenceId) {
    const rid = o.recurrenceId;
    const before = overrideOf(entry, rid);
    if (
      !(await entries.setOccurrence(entry.id, rid, {
        ...before,
        cancelled: true,
      }))
    )
      return;
    toasts.show(label, {
      detail: "Deleted",
      icon: Trash,
      action: {
        label: "Undo",
        run: () =>
          void entries.setOccurrence(
            entry.id,
            rid,
            Object.keys(before).length ? before : null,
          ),
      },
    });
    return;
  }
  if (!(await entries.remove(entry.id))) return;
  toasts.show(label, {
    detail: "Deleted",
    icon: Trash,
    action: { label: "Undo", run: () => void restore(entry) },
  });
}

/** Adds a deleted entry back, with the changes made to single occurrences. */
async function restore(entry: Entry) {
  const {
    id: _,
    createdAt: __,
    updatedAt: ___,
    overrides,
    uid: ____,
    ...input
  } = entry;
  const copy = entries.add(input as Parameters<typeof entries.add>[0]);
  if (!overrides?.length || !(await entries.creates.ready(copy.id))) return;
  for (const { recurrenceId, ...change } of overrides)
    await entries.setOccurrence(copy.id, recurrenceId, change);
}

/**
 * Reserve an hour on the selected day or the task's due date. Without a due
 * time, start at the next quarter hour today or at 09:00 on other days.
 */
export async function addBlockFor(owner: Owner, selectedDay?: string) {
  const today = localDay();
  const task = "taskId" in owner ? tasks.byId.get(owner.taskId) : undefined;
  const due = task ? dueOf(task) : undefined;
  const dueOn = due ? dueDay(due) : "";
  const day = selectedDay ?? (dueOn > today ? dueOn : today);
  const time = due && dueOn >= today ? dueTime(due) : undefined;
  const timed = time ? parseMinutes(time) : null;
  const now = new Date();
  const next = Math.ceil((now.getHours() * 60 + now.getMinutes()) / 15) * 15;
  const minutes = timed ?? (day === today ? Math.min(next, 23 * 60) : 9 * 60);
  const entry = entries.add({
    ...owner,
    startAt: atMinutes(day, minutes),
    endAt: atMinutes(day, minutes + 60),
  });
  calendar.anchor = day;
  await goto("/calendar");
  calendar.selectEntry({ entryId: entry.id });
}
