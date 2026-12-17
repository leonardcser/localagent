import { reportError } from "#lib/api/client.ts";
import * as api from "#lib/api/habits.ts";
import type { DayOff, Evening, Habit, HabitDay } from "#lib/api/types.ts";
import {
  progress,
  sameDay,
  type TrackedHabit,
  tapped,
  tracked,
} from "#lib/domain/habits.ts";
import { compareRanks } from "#lib/domain/ordering.ts";
import { newId } from "./creates.ts";
import { Removals } from "./removals.svelte.ts";

/** A routine row: one time of day of a habit. */
export const slotKey = (id: string, slot: number) => `${id}:${slot}`;
const firstRank = (h: Habit) =>
  h.slots.map((s) => s.rank).toSorted(compareRanks)[0] ?? "";
const byRoutine = (a: Habit, b: Habit) =>
  compareRanks(firstRank(a), firstRank(b));

class Habits {
  private raw = $state<Habit[]>([]);
  private rawDaysOff = $state<DayOff[]>([]);
  private removals = new Removals();
  daysOff = $derived(
    this.rawDaysOff.filter((d) => !d.habitId || !this.removals.has(d.habitId)),
  );
  /** Habits in routine order, each with the days off that cover it. */
  all: TrackedHabit[] = $derived(
    tracked(
      this.raw.filter((h) => !this.removals.has(h.id)),
      this.daysOff,
    ).toSorted(byRoutine),
  );
  target = $state(80);
  evening = $state<Evening>({ atStake: "", review: "" });
  loaded = $state(false);
  failed = $state(false);
  private revision = 0;
  private pending = new Set<string>();

  private loading: Promise<void> | null = null;

  /** Every slot's rank, for placing one among all habits' routine rows. */
  ranks = $derived(this.all.flatMap((h) => h.slots.map((s) => s.rank)));

  load(): Promise<void> {
    this.loading ??= this.fetch();
    return this.loading;
  }

  refresh() {
    if (this.revision > 0) void this.fetch();
  }

  // Don't overwrite optimistic check-ins with a stale read or our own live echo.
  private async fetch() {
    if (this.pending.size) return;
    const revision = ++this.revision;
    try {
      const data = await api.listHabits();
      if (revision !== this.revision) return;
      this.raw = data.habits;
      this.rawDaysOff = data.daysOff;
      this.target = data.target;
      this.evening = data.evening;
      this.loaded = true;
      this.failed = false;
    } catch (err) {
      if (revision !== this.revision) return;
      this.loading = null;
      this.failed = true;
      reportError(err, "Couldn't load habits", () => this.load());
    }
  }

  async change(action: () => Promise<unknown>) {
    try {
      await action();
      await this.fetch();
      return true;
    } catch (err) {
      reportError(err, "Couldn't save habits");
      return false;
    }
  }

  create(input: api.HabitPatch) {
    return this.change(() => api.habitApi.create({ ...input, id: newId() }));
  }

  update(id: string, patch: api.HabitPatch) {
    return this.change(() => api.habitApi.update(id, patch));
  }

  /** Hides the habit at once; it is deleted with its history unless the
   * toast's Undo is used. */
  remove(id: string) {
    this.removals.remove([id], {
      message: "Habit deleted",
      failed: "Couldn't delete the habit",
      send: (keepalive) => api.habitApi.remove(id, keepalive),
      drop: () => {
        this.raw = this.raw.filter((h) => h.id !== id);
        this.rawDaysOff = this.rawDaysOff.filter((d) => d.habitId !== id);
      },
    });
  }

  /** Excuses days for one habit, or all without `habitId`. */
  addDayOff(input: api.DayOffPatch & { startOn: string }) {
    return this.change(() => api.dayOffApi.create({ ...input, id: newId() }));
  }

  updateDayOff(id: string, patch: api.DayOffPatch) {
    return this.change(() => api.dayOffApi.update(id, patch));
  }

  removeDayOff(id: string) {
    return this.change(() => api.dayOffApi.remove(id));
  }

  /** Puts a routine row (keyed by `slotKey`) at a new rank, in `stack` or in
   * none. */
  async move(key: string, rank: string, stack: string | undefined) {
    const [habitId, slot] = key.split(":");
    const h = this.raw.find((h) => h.id === habitId);
    if (!h) return;
    Object.assign(h.slots[Number(slot)], { rank, stack });
    const slots = h.slots.map((s) => ({ ...s, stack: s.stack ?? null }));
    const saved = await this.change(() => api.habitApi.update(h.id, { slots }));
    if (!saved) await this.fetch();
  }

  /** Stacks a routine row onto another (both keyed by `slotKey`), or takes
   * it out of its stack without `onto`. */
  stack(key: string, onto?: string) {
    const [id, slot] = key.split(":");
    const target = onto?.split(":");
    return this.change(() =>
      api.stackSlot(
        id,
        Number(slot),
        target ? { habitId: target[0], slot: Number(target[1]) } : null,
      ),
    );
  }

  /** One tap on a habit's row for a time of day. */
  tap(h: Habit, day: string, slot = 0) {
    return this.save(h, day, tapped(h, progress(h, day), slot));
  }

  async save(h: Habit, day: string, record: HabitDay) {
    const key = `${h.id}:${day}`;
    let saved = progress(h, day);
    if (sameDay(saved, record)) return;
    h.days[day] = record;
    // Coalesce rapid taps while a write for this day is in flight.
    if (this.pending.has(key)) return;
    this.pending.add(key);
    this.revision++;
    try {
      while (!sameDay(saved, h.days[day])) {
        const next = h.days[day];
        await api.setDay(h.id, day, next);
        saved = next;
      }
    } catch (err) {
      h.days[day] = saved;
      reportError(err, "Couldn't save check-in");
    } finally {
      this.pending.delete(key);
      void this.fetch();
    }
  }
}

export const habits = new Habits();
