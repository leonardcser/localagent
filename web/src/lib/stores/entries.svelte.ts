import { withoutNulls } from "#lib/api/resource.ts";
import { reportError } from "#lib/api/client.ts";
import {
  changeOccurrence,
  entryApi,
  listEntries,
  restoreOccurrence,
} from "#lib/api/entries.ts";
import type {
  Entry,
  EntryPatch,
  Occurrence,
  Override,
} from "#lib/api/types.ts";
import { fromLocal } from "#lib/domain/taskDates.ts";
import { calendars } from "./calendars.svelte.ts";
import { Creates, newId } from "./creates.ts";
import { tags } from "./tags.svelte.ts";
import { tasks } from "./tasks.svelte.ts";

/** What a new entry needs: when, and a title or an owner. */
export type EntryInput = EntryPatch &
  ({ startOn: string; endOn: string } | { startAt: number; endAt: number });

/** The span an entry's single occurrence covers, as the calendar draws it. */
function span(e: Entry): [number, number] {
  return e.startOn && e.endOn
    ? [fromLocal(e.startOn), fromLocal(e.endOn)]
    : [e.startAt ?? 0, e.endAt ?? 0];
}

/** The one occurrence of an entry that doesn't repeat. */
function single(e: Entry, title: string): Occurrence {
  const [start, end] = span(e);
  return {
    entryId: e.id,
    start,
    end,
    startOn: e.startOn,
    endOn: e.endOn,
    title,
    notes: e.notes,
    location: e.location,
  };
}

/**
 * Calendar entries and their occurrences over a window of time the pages
 * ask for, kept live by the shell. Repeating entries expand on the server;
 * changes to a single entry show at once and roll back on failure.
 */
class Entries {
  entries = $state<Entry[]>([]);
  occurrences = $state<Occurrence[]>([]);
  loaded = $state(false);
  readonly creates = new Creates();
  private window: [number, number] | null = null;
  private fetching: Promise<void> | null = null;
  private stale = false;

  byId = $derived(new Map(this.entries.map((e) => [e.id, e])));

  /** Loads [start, end) along with what is loaded already. */
  async cover(start: number, end: number): Promise<void> {
    const w = this.window;
    if (w && w[0] <= start && end <= w[1]) return this.fetching ?? undefined;
    this.window = w
      ? [Math.min(w[0], start), Math.max(w[1], end)]
      : [start, end];
    return this.refresh();
  }

  /** Reloads the window; calls while a load runs are folded into one more. */
  async refresh(): Promise<void> {
    if (!this.window) return;
    if (this.fetching) {
      this.stale = true;
      return this.fetching;
    }
    this.fetching = (async () => {
      do {
        this.stale = false;
        const [start, end] = this.window as [number, number];
        try {
          const res = await listEntries({ start, end });
          this.entries = res.entries;
          this.occurrences = res.occurrences;
          this.loaded = true;
        } catch (err) {
          reportError(err, "Couldn't load the calendar", () => this.refresh());
          return;
        }
      } while (this.stale);
    })().finally(() => (this.fetching = null));
    return this.fetching;
  }

  /** What an entry shows as: its own title, or its task's or habit's. */
  title(e: Pick<Entry, "title" | "taskId" | "habitId">, habit?: string) {
    if (e.title) return e.title;
    if (e.taskId) return tasks.byId.get(e.taskId)?.title ?? "";
    return habit ?? "";
  }

  private put(e: Entry, title = this.title(e)) {
    const others = this.entries.filter((x) => x.id !== e.id);
    this.entries = [...others, e];
    const rest = this.occurrences.filter((o) => o.entryId !== e.id);
    this.occurrences = e.rrule ? rest : [...rest, single(e, title)];
  }

  private drop(id: string) {
    this.entries = this.entries.filter((e) => e.id !== id);
    this.occurrences = this.occurrences.filter((o) => o.entryId !== id);
  }

  /** Adds an entry to the default calendar unless one is given; it shows at once. */
  add(input: EntryInput): Entry {
    const now = Date.now();
    const entry: Entry = {
      ...withoutNulls<Entry>(input),
      id: newId(),
      calendarId: input.calendarId ?? calendars.defaultId,
      status: input.status ?? "confirmed",
      busy: input.busy ?? true,
      reminders: input.reminders ?? [],
      tagIds: input.tagIds ?? [],
      createdAt: now,
      updatedAt: now,
    };
    this.put(entry);
    void this.creates.track(entry.id, async () => {
      if (
        (input.taskId && !(await tasks.creates.ready(input.taskId))) ||
        !(await tags.creates.allReady(input.tagIds ?? []))
      ) {
        this.drop(entry.id);
        return false;
      }
      try {
        this.put(
          await entryApi.create({
            ...input,
            id: entry.id,
            calendarId: entry.calendarId,
          }),
        );
        if (entry.rrule) void this.refresh();
        return true;
      } catch (err) {
        this.drop(entry.id);
        reportError(err, "Couldn't add to the calendar", () => this.add(input));
        return false;
      }
    });
    return entry;
  }

  /** Changes an entry, or the whole series of a repeating one. */
  async update(id: string, patch: EntryPatch): Promise<Entry | null> {
    const before = this.byId.get(id);
    const occurrences = this.occurrences;
    if (before) this.put({ ...before, ...withoutNulls<Entry>(patch) });
    if (
      !(await this.creates.ready(id)) ||
      !(await tags.creates.allReady(patch.tagIds ?? []))
    )
      return null;
    try {
      const updated = await entryApi.update(id, patch);
      this.put(updated);
      if (updated.rrule || before?.rrule) void this.refresh();
      return updated;
    } catch (err) {
      if (before) {
        this.put(before);
        this.occurrences = occurrences;
      }
      reportError(err, "Couldn't save", () => this.update(id, patch));
      return null;
    }
  }

  /** Moves, changes or cancels one occurrence of a series; null puts it back. */
  async setOccurrence(
    id: string,
    recurrenceId: string,
    change: Omit<Override, "recurrenceId"> | null,
  ): Promise<boolean> {
    try {
      const updated = change
        ? await changeOccurrence(id, change, recurrenceId)
        : await restoreOccurrence(id, recurrenceId);
      this.put(updated);
      await this.refresh();
      return true;
    } catch (err) {
      reportError(err, "Couldn't change this occurrence");
      return false;
    }
  }

  async remove(id: string): Promise<boolean> {
    const before = this.byId.get(id);
    const occurrences = this.occurrences;
    this.drop(id);
    if (!(await this.creates.ready(id))) return true;
    try {
      await entryApi.remove(id);
      return true;
    } catch (err) {
      if (before) {
        this.entries = [...this.entries, before];
        this.occurrences = occurrences;
      }
      reportError(err, "Couldn't delete", () => this.remove(id));
      return false;
    }
  }

  /** A live change: a single entry updates in place, anything else reloads. */
  applyEvent(action: "created" | "updated" | "deleted", e: Entry) {
    const visible = calendars.byId.get(e.calendarId)?.visible ?? true;
    if (action === "deleted" || !visible) this.drop(e.id);
    else if (!e.rrule && !this.byId.get(e.id)?.rrule) this.put(e);
    else void this.refresh();
  }
}

export const entries = new Entries();
