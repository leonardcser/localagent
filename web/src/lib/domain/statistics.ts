import type { Entry, Occurrence, Task } from "../api/types.ts";
import { addOutcome, focusDone, isWon, outcome } from "./day.ts";
import { addDays, dueDay, localDay, parseDay } from "./dates.ts";
import { habitHistory, type TrackedHabit } from "./habits.ts";
import { deadlineOf, dueOf } from "./taskDates.ts";

/** Time reserved on the calendar, for a task, a habit or an event. */
export interface Scheduled {
  start: number;
  end: number;
  kind: "task" | "habit" | "event";
}

/** The timed occurrences of entries that were not cancelled. */
export function scheduledTime(
  entries: Map<string, Entry>,
  occurrences: Occurrence[],
): Scheduled[] {
  const out: Scheduled[] = [];
  for (const o of occurrences) {
    const e = entries.get(o.entryId);
    if (!e || o.startOn || e.status === "cancelled") continue;
    const kind = e.taskId ? "task" : e.habitId ? "habit" : "event";
    out.push({ start: o.start, end: o.end, kind });
  }
  return out;
}

export type Statistics = ReturnType<typeof statistics>;
export type Period = 7 | 30 | 90;
export type Metric = "tasks" | "habits" | "time";

function bucket(day: string) {
  return {
    day,
    completed: 0,
    /** Tasks done by the day they were planned for. */
    kept: 0,
    /** Tasks planned for the day that were pushed back, done late or left open. */
    broken: 0,
    /** The day's focus tasks, and those done by the day. */
    focus: 0,
    focusDone: 0,
    done: 0,
    due: 0,
    scheduled: 0,
  };
}

export type Bucket = ReturnType<typeof bucket>;

/** The daily habit rate uses scheduled opportunities, not an average of percentages. */
export function habitRate(b: Pick<Bucket, "done" | "due">) {
  return b.due ? Math.floor((100 * b.done) / b.due) : null;
}

/** The share of planned days honored, null when nothing was planned. */
export function keptRate(b: Pick<Bucket, "kept" | "broken">) {
  const total = b.kept + b.broken;
  return total ? Math.floor((100 * b.kept) / total) : null;
}

export function metricValue(b: Bucket, metric: Metric) {
  if (metric === "tasks") return b.completed;
  if (metric === "habits") return habitRate(b);
  return b.scheduled;
}

/** Habit completion by weekday (Monday first), weighting each check-in
 * opportunity. A weekday without scheduled habits is null, not zero. */
export function weekdayRates(bars: Bucket[]) {
  const days = Array.from({ length: 7 }, () => ({ done: 0, due: 0 }));
  for (const b of bars) {
    const d = days[(parseDay(b.day).getDay() + 6) % 7];
    d.done += b.done;
    d.due += b.due;
  }
  return days.map((d) => ({ ...d, rate: habitRate(d) }));
}

/** Daily observations stay separate even over longer periods. A task left
 * open counts against its planned day only once that day is over; cancelled
 * tasks count only their postponements. */
export function statistics(
  tasks: Task[],
  habits: TrackedHabit[],
  scheduled: Scheduled[],
  target: number,
  focusTarget: number,
  end: string,
  period: Period,
  today: string,
) {
  const start = addDays(end, 1 - period);
  const bars = Array.from({ length: period }, (_, i) =>
    bucket(addDays(start, i)),
  );
  const hours = Array.from({ length: 7 }, () =>
    Array.from({ length: 12 }, () => ({ tasks: 0, time: 0 })),
  );
  const total = bucket(start);
  const after = parseDay(addDays(end, 1)).getTime();
  const first = parseDay(start).getTime();
  const { rows, scores, wins, perfect, tracked, weekly } = habitHistory(
    habits,
    bars.map((b) => b.day),
    target,
  );
  const byDay = new Map<string, Bucket>();
  for (const [i, bar] of bars.entries()) {
    byDay.set(bar.day, bar);
    bar.done = scores[i].done;
    bar.due = scores[i].total;
  }

  let created = 0,
    postponed = 0,
    deadlines = 0,
    deadlinesMet = 0;
  for (const task of tasks) {
    if (task.createdAt >= first && task.createdAt < after) created++;
    for (const day of task.postponed ?? []) {
      const bar = byDay.get(day);
      if (!bar) continue;
      bar.broken++;
      postponed++;
    }
    if (task.status === "cancelled") continue;
    for (const day of task.focus) {
      const bar = byDay.get(day);
      if (!bar) continue;
      bar.focus++;
      if (focusDone(task, day)) bar.focusDone++;
    }
    const due = dueOf(task);
    const planned = due ? byDay.get(dueDay(due)) : undefined;
    if (planned) addOutcome(planned, planned.day, outcome(task), today);
    if (task.status !== "done" || !task.closedAt) continue;
    const timestamp = new Date(task.closedAt);
    const day = localDay(timestamp);
    if (task.closedAt < first || task.closedAt >= after) continue;
    hours[(timestamp.getDay() + 6) % 7][Math.floor(timestamp.getHours() / 2)]
      .tasks++;
    const bar = byDay.get(day);
    if (bar) bar.completed++;
    const deadline = deadlineOf(task);
    if (deadline) {
      deadlines++;
      if (day <= dueDay(deadline)) deadlinesMet++;
    }
  }

  // An occurrence can cross midnight or a chart boundary. Clip it to each
  // local interval, counting the occurrence itself only once in the summary.
  // Split at local two-hour windows, including short and long DST days.
  let count = 0,
    habitTime = 0,
    eventTime = 0,
    taskTime = 0;
  for (const span of scheduled) {
    const from = Math.max(first, span.start);
    const to = Math.min(after, span.end);
    if (from >= to) continue;
    count++;
    if (span.kind === "habit") habitTime += to - from;
    else if (span.kind === "task") taskTime += to - from;
    else eventTime += to - from;
    for (let cursor = from; cursor < to; ) {
      const local = new Date(cursor);
      const window = Math.floor(local.getHours() / 2);
      const weekday = (local.getDay() + 6) % 7;
      const bar = byDay.get(localDay(local));
      const next = Math.min(to, local.setHours(2 * window + 2, 0, 0, 0));
      hours[weekday][window].time += next - cursor;
      if (bar) bar.scheduled += next - cursor;
      cursor = next;
    }
  }
  for (const bar of bars) {
    total.completed += bar.completed;
    total.kept += bar.kept;
    total.broken += bar.broken;
    total.focus += bar.focus;
    total.focusDone += bar.focusDone;
    total.done += bar.done;
    total.due += bar.due;
    total.scheduled += bar.scheduled;
  }
  const won = bars.map((bar, i) => {
    const needed = Math.min(focusTarget, bar.focus);
    return isWon(scores[i], {
      done: bar.focusDone,
      total: bar.focus,
      needed,
      reached: bar.focusDone >= needed,
      remaining: Math.max(0, needed - bar.focusDone),
    });
  });
  return {
    start,
    end,
    hours,
    bars,
    total,
    created,
    postponed,
    deadlines,
    deadlinesMet,
    won,
    daysWon: won.filter(Boolean).length,
    completionDays: bars.filter((bar) => bar.completed).length,
    rows,
    wins,
    perfect,
    tracked,
    weekly,
    count,
    taskTime,
    habitTime,
    eventTime,
  };
}
