import type { DayOff, Habit, HabitDay } from "#lib/api/types.ts";
import { startOfWeek, weekDays } from "./calendar.ts";
import { addDays, daysBetween, parseDay } from "./dates.ts";

export const maxHabitAmount = 1_000_000;
/** A rated habit scores each day from 1 to this. */
export const ratingScale = 5;
/** Larger count goals keep a counter: their segments would be too thin. */
export const maxSegments = 12;
export const weekdays = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/** How often a habit is due: every day, on set days, a number of days a week
 * (planned on `days`), or every few days and until done. */
export type Schedule =
  | { repeat: "daily" }
  | { repeat: "days"; days: number }
  | { repeat: "weekly"; goal: number; days: number }
  | { repeat: "every"; every: number };
type ScheduleFields = Pick<Habit, "weeklyGoal" | "weekdays" | "every">;
const allDays = 127;

export function schedule(h: ScheduleFields): Schedule {
  if (h.weeklyGoal)
    return { repeat: "weekly", goal: h.weeklyGoal, days: h.weekdays };
  if (h.every) return { repeat: "every", every: h.every };
  if (h.weekdays === allDays) return { repeat: "daily" };
  return { repeat: "days", days: h.weekdays };
}

/** The habit's settings that hold a schedule. */
export function scheduleFields(s: Schedule): ScheduleFields {
  const none = { weeklyGoal: 0, weekdays: allDays, every: 0 };
  switch (s.repeat) {
    case "daily":
      return none;
    case "days":
      return { ...none, weekdays: s.days };
    case "weekly":
      return { ...none, weeklyGoal: s.goal, weekdays: s.days };
    case "every":
      return { ...none, every: s.every };
  }
}

const dayNames = (mask: number) =>
  weekdays.filter((_, i) => mask & (1 << i)).join(", ");

export function cadence(h: Habit): string {
  const s = schedule(h);
  switch (s.repeat) {
    case "daily":
      return "Daily";
    case "days":
      return dayNames(s.days);
    case "weekly":
      return `${s.goal}× a week${s.days ? ` · ${dayNames(s.days)}` : ""}`;
    case "every":
      return `Every ${s.every} days`;
  }
}

const onWeekday = (mask: number, day: string) =>
  !!(mask & (1 << ((parseDay(day).getDay() + 6) % 7)));

/** A day a weekly goal is planned for, when it joins the daily list. */
export function planned(h: Habit, day: string): boolean {
  const s = schedule(h);
  return s.repeat === "weekly" && onWeekday(s.days, day);
}

/** Between two times of a habit repeated every few days: done fewer than
 * `every` days before `day`. */
function resting(h: Habit, day: string): boolean {
  if (!h.every) return false;
  let last = "";
  for (const [d, entry] of Object.entries(h.days))
    if (d < day && d > last && metGoal(entry)) last = d;
  return !!last && daysBetween(last, day) < h.every;
}

/** A habit with the days off that cover it: its own and every habit's. */
export type TrackedHabit = Habit & { daysOff: DayOff[] };

/** Each habit with its days off. */
export function tracked(habits: Habit[], daysOff: DayOff[]): TrackedHabit[] {
  return habits.map((h) => ({
    ...h,
    daysOff: daysOff.filter((d) => !d.habitId || d.habitId === h.id),
  }));
}

/** The day off covering `day`, if any. */
export function dayOffOn(daysOff: DayOff[], day: string): DayOff | undefined {
  return daysOff.find((d) => day >= d.startOn && (!d.endOn || day < d.endOn));
}

export function scheduled(h: TrackedHabit, day: string): boolean {
  if (
    day < h.startOn ||
    (h.endOn && day >= h.endOn) ||
    dayOffOn(h.daysOff, day) ||
    resting(h, day)
  )
    return false;
  const s = schedule(h);
  return s.repeat !== "days" || onWeekday(s.days, day);
}

export type Tracking = "check" | "count" | "rating" | "times";

/** How a day is checked in: rated, checked off at each of several times of
 * day, counted toward its goal, or checked off. A count follows the day's own
 * goal, so days logged under an older goal keep theirs. */
export function tracking(h: Habit, entry: HabitDay): Tracking {
  if (h.rating) return "rating";
  if (h.slots.length > 1) return "times";
  return entry.goal > 1 ? "count" : "check";
}

/**
 * Where a habit sits on the habits page on `day`. Counts and habits to avoid
 * run all day and stay put; everything else is a step of the daily routine,
 * done in order; weekly goals have their own finish line, and join the daily
 * routine on their planned days.
 */
export type Section = "allDay" | "daily" | "weekly";

export function section(h: Habit, day: string): Section {
  if (h.weeklyGoal && !planned(h, day)) return "weekly";
  if (h.negative || (!h.rating && h.slots.length === 1 && h.amountGoal > 1))
    return "allDay";
  return "daily";
}

const bit = (slot: number) => 1 << slot;

/** Whether one time of day is done; a habit done once is done when met. */
export function slotDone(h: Habit, entry: HabitDay, slot: number): boolean {
  return h.slots.length > 1
    ? !!((entry.checked ?? 0) & bit(slot))
    : metGoal(entry);
}

/** Whether one time of day was let go: not done, and no longer asked for. */
export function slotMissed(entry: HabitDay, slot: number): boolean {
  return !!((entry.missed ?? 0) & bit(slot));
}

/** Nothing left to do on the day: met, or every time done or let go. */
export function settled(h: Habit, entry: HabitDay): boolean {
  return (
    metGoal(entry) ||
    h.slots.every((_, i) => slotDone(h, entry, i) || slotMissed(entry, i))
  );
}

/** The most times a day a habit can be done at set points of the routine. */
export const maxSlots = 6;
const presets: Record<number, string[]> = {
  2: ["Morning", "Evening"],
  3: ["Morning", "Midday", "Evening"],
  4: ["Morning", "Midday", "Afternoon", "Evening"],
};

/** Suggested labels for `n` times a day, "" where none fits. */
export function slotPresets(n: number): string[] {
  return Array.from({ length: n }, (_, i) => presets[n]?.[i] ?? "");
}

/** A slot's name for a row, such as "Morning", or "2nd time" unlabeled. */
export function slotLabel(h: Habit, slot: number): string {
  if (h.slots.length === 1) return "";
  const ordinal = ["1st", "2nd", "3rd"][slot] ?? `${slot + 1}th`;
  return h.slots[slot].label || `${ordinal} time`;
}

export function progress(h: Habit, day: string): HabitDay {
  return h.days[day] ?? { amount: h.negative ? 1 : 0, goal: h.amountGoal };
}

/** How far a day got, 0 to 1: a met goal is complete, a rating is out of
 * the scale. */
export function share(h: Habit, entry: HabitDay): number {
  if (metGoal(entry)) return 1;
  const out = tracking(h, entry) === "rating" ? ratingScale : entry.goal;
  return entry.amount / out;
}

/** What a habit asks for, such as "8 glasses · +1 per tap". */
export function goalLabel(h: Habit): string {
  if (h.negative) return "Avoid";
  if (h.slots.length > 1)
    return h.slots.map((_, i) => slotLabel(h, i)).join(" + ");
  if (h.rating) return `Rated 1-${ratingScale}, good from ${h.amountGoal}`;
  if (h.amountGoal > 1)
    return `${h.amountGoal} ${h.unit || "times"} · +${h.amountStep} per tap`;
  return "Build";
}

/** A day's result in words, such as "3/8 glasses", "4/5" or "Done". */
export function dayLabel(h: Habit, entry: HabitDay): string {
  switch (tracking(h, entry)) {
    case "rating":
      return entry.amount ? `${entry.amount}/${ratingScale}` : "Not rated";
    case "count":
      return `${entry.amount}/${entry.goal} ${h.unit}`.trim();
    case "times":
      return `${entry.amount}/${entry.goal} times`;
    default:
      if (metGoal(entry)) return h.negative ? "Avoided" : "Done";
      return h.negative ? "Slip" : "Open";
  }
}

/** The day with a new amount (a rating, count or check). Doing some of it
 * takes back letting it go. */
export function withAmount(entry: HabitDay, amount: number): HabitDay {
  return { ...entry, amount, missed: amount ? 0 : entry.missed };
}

/** The day after a tap on a habit's row for `slot`: that time checked or
 * unchecked, a check toggled, or a count stepped up. */
export function tapped(h: Habit, entry: HabitDay, slot = 0): HabitDay {
  if (h.slots.length > 1) {
    const checked = (entry.checked ?? 0) ^ bit(slot);
    return {
      ...entry,
      checked,
      amount: checked.toString(2).replaceAll("0", "").length,
      missed: (entry.missed ?? 0) & ~bit(slot),
    };
  }
  if (entry.goal === 1) return withAmount(entry, entry.amount ? 0 : 1);
  return withAmount(
    entry,
    Math.min(maxHabitAmount, entry.amount + h.amountStep),
  );
}

/** How often each time of day was done over the days a habit was due. */
export function slotRates(h: Habit, days: (HabitDay | null)[]) {
  const due = days.filter((e) => e !== null);
  return h.slots.map((_, i) => ({
    label: slotLabel(h, i),
    percent: Math.floor(
      (100 * due.filter((e) => slotDone(h, e, i)).length) /
        Math.max(1, due.length),
    ),
  }));
}

export function sameDay(a: HabitDay, b: HabitDay): boolean {
  return (
    a.amount === b.amount &&
    (a.checked ?? 0) === (b.checked ?? 0) &&
    (a.missed ?? 0) === (b.missed ?? 0)
  );
}

/** The day with one time of day let go ("Not today"), or taken back. */
export function letGo(entry: HabitDay, slot: number, miss: boolean) {
  const missed = miss
    ? (entry.missed ?? 0) | bit(slot)
    : (entry.missed ?? 0) & ~bit(slot);
  return { ...entry, missed };
}

export function metGoal(entry: HabitDay): boolean {
  return entry.amount >= entry.goal;
}

/** A logged slip: a day of a habit to avoid that it was not avoided. */
export function slipped(h: Pick<Habit, "negative">, entry: HabitDay): boolean {
  return h.negative && !metGoal(entry);
}

export function isDone(h: TrackedHabit, day: string, today: string): boolean {
  return day <= today && scheduled(h, day) && metGoal(progress(h, day));
}

/** Flexible goals count distinct days, not blocks. Monday is consistent across devices. */
export function weekCount(
  h: TrackedHabit,
  day: string,
  through: string,
): number {
  return weekDays(day, 1).filter((d) => isDone(h, d, through)).length;
}

/** Count progress up to each goal. Extra days can't fill another habit's quota. */
export function weekScore(
  flexible: TrackedHabit[],
  day: string,
  today: string,
) {
  let done = 0;
  let total = 0;
  let wins = 0;
  for (const h of flexible) {
    const count = weekCount(h, day, today);
    total += h.weeklyGoal;
    done += Math.min(count, h.weeklyGoal);
    if (count >= h.weeklyGoal) wins++;
  }
  const percent = total ? Math.floor((done * 100) / total) : 0;
  return { done, total, wins, percent };
}

/** Flexible habits have their own weekly finish line, not seven daily obligations. */
export function dayScore(
  habits: TrackedHabit[],
  day: string,
  today: string,
  target: number,
) {
  let done = 0;
  let total = 0;
  for (const h of habits) {
    if (h.weeklyGoal || !scheduled(h, day)) continue;
    total++;
    if (day <= today && metGoal(progress(h, day))) done++;
  }
  return score(done, total, target);
}

function score(done: number, total: number, target: number) {
  const percent = total ? Math.floor((done * 100) / total) : 0;
  const required = Math.ceil((target * total) / 100);
  const remaining = Math.max(0, required - done);
  return {
    done,
    total,
    percent,
    required,
    remaining,
    reached: total > 0 && remaining === 0,
  };
}

/** One pass over past dates supplies both per-habit history and daily scores.
 * null means a day off, distinct from zero progress on a scheduled day. */
export function habitHistory(
  habits: TrackedHabit[],
  dates: string[],
  target: number,
) {
  const counts = dates.map(() => ({ done: 0, total: 0 }));
  let weekly = 0;
  const rows = habits
    .map((h) => {
      let due = 0;
      let done = 0;
      const days = dates.map((day, i) => {
        if (!scheduled(h, day)) return null;
        const entry = progress(h, day);
        const completed = Number(metGoal(entry));
        due++;
        done += completed;
        if (!h.weeklyGoal) {
          counts[i].total++;
          counts[i].done += completed;
        }
        return entry;
      });
      if (h.weeklyGoal) weekly += done;
      return { h, days, due, done };
    })
    .filter((row) => row.due);
  const scores = counts.map(({ done, total }) => score(done, total, target));
  const tracked = scores.filter((s) => s.total).length;
  const wins = scores.filter((s) => s.reached).length;
  const perfect = scores.filter((s) => s.percent === 100).length;
  return { rows, scores, weekly, tracked, wins, perfect };
}

export interface Streak {
  /** Days (or weeks) met since the streak began. */
  count: number;
  /** The last closed day (or week) was missed: one more miss ends it. */
  fragile: boolean;
}

/**
 * Never miss twice: a single missed day (or week) is forgiven, two in a row
 * end the streak; any slip ends a habit to quit. A still-open day or week is not a miss yet; a logged slip
 * is.
 */
export function streak(h: TrackedHabit, through: string): Streak {
  let count = 0;
  let fragile = false;
  // Whether the last period looked at, a newer one, was missed.
  let missed = false;
  let newest = true;
  const visit = (met: boolean) => {
    if (met) count++;
    else if (missed || h.quit) return false;
    if (newest) fragile = !met;
    missed = !met;
    newest = false;
    return true;
  };
  if (h.weeklyGoal) {
    const current = startOfWeek(through, 1);
    for (
      let week = current;
      addDays(week, 6) >= h.startOn;
      week = addDays(week, -7)
    ) {
      const met = weekCount(h, week, through) >= h.weeklyGoal;
      // An interrupted week can earn a win, but is never a miss.
      if (
        !met &&
        weekDays(week, 1).some((d) => d <= through && dayOffOn(h.daysOff, d))
      )
        continue;
      const open =
        week === current && !(through === addDays(week, 6) && h.negative);
      if (!met && open) continue;
      if (!visit(met)) break;
    }
  } else {
    for (let d = through; d >= h.startOn; d = addDays(d, -1)) {
      if (!scheduled(h, d)) continue;
      const entry = progress(h, d);
      const met = metGoal(entry);
      // Today stays open until done or let go.
      if (!met && d === through && !h.negative && !settled(h, entry)) continue;
      if (!visit(met)) break;
    }
  }
  return { count, fragile: fragile && count > 0 };
}

/** Whether `day` counts toward the streak: its goal met, or its week's. */
export function kept(h: TrackedHabit, day: string, today: string): boolean {
  return h.weeklyGoal
    ? weekCount(h, day, today) >= h.weeklyGoal
    : metGoal(progress(h, day));
}

/**
 * A streak that ends unless the habit is done today: a daily habit to build,
 * still open on `day` (today) with a run behind it.
 */
export function atStake(h: TrackedHabit, day: string, today: string): boolean {
  return (
    day === today &&
    !h.weeklyGoal &&
    !h.negative &&
    !settled(h, progress(h, day)) &&
    streak(h, day).count > 0
  );
}
