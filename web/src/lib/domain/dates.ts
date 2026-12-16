// Calendar-day math in the user's local time zone. Task due dates are plain
// "YYYY-MM-DD" (optionally "YYYY-MM-DDTHH:MM") strings without a zone, so they
// are compared as local days, never through UTC (`toISOString`).
//
// Two kinds of day: the calendar date of a moment (`localDay`) and the day it
// counts for (`countedDay`). The day ends a set time after midnight, so a late
// night still counts for the evening before: habits, focus and done tasks
// follow it, while the calendar and time tracking keep to dates.

/** Minutes after midnight the day ends unless the user sets it: 04:00. */
export const DEFAULT_DAY_END = 240;

/** Minutes after midnight the day ends, as the user set it. */
let dayEnd = DEFAULT_DAY_END;

/** Sets when the day ends, in minutes after midnight. */
export function setDayEnd(minutes: number) {
  dayEnd = minutes;
}

/** "YYYY-MM-DD" of `d` in local time. */
export function localDay(d: Date = new Date()): string {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

/** The day a moment counts for: before the day ends, the day before. */
export function countedDay(d: Date | number = new Date()): string {
  const t = new Date(d);
  const day = localDay(t);
  return t.getHours() * 60 + t.getMinutes() < dayEnd ? addDays(day, -1) : day;
}

/** Local midnight of a "YYYY-MM-DD" day. */
export function parseDay(day: string): Date {
  const [y, m, d] = day.slice(0, 10).split("-").map(Number);
  return new Date(y, m - 1, d);
}

/** The day `n` calendar days after `day` (DST-safe). */
export function addDays(day: string, n: number): string {
  const d = parseDay(day);
  d.setDate(d.getDate() + n);
  return localDay(d);
}

/** The same day next month, clamped to the month's last day. */
export function addMonths(day: string, n: number): string {
  const d = parseDay(day);
  const target = new Date(d.getFullYear(), d.getMonth() + n, 1);
  const last = new Date(
    target.getFullYear(),
    target.getMonth() + 1,
    0,
  ).getDate();
  target.setDate(Math.min(d.getDate(), last));
  return localDay(target);
}

/** Whole calendar days from `from` to `to` (negative when `to` is earlier). */
export function daysBetween(from: string, to: string): number {
  const a = parseDay(from);
  const b = parseDay(to);
  return Math.round((b.getTime() - a.getTime()) / 86_400_000);
}

/** The date part of a due value ("2026-12-06T09:00" -> "2026-12-06"). */
export function dueDay(due: string): string {
  return due.slice(0, 10);
}

/** The time part of a due value, if any ("09:00"). */
export function dueTime(due: string): string | undefined {
  const t = due.split("T")[1];
  return t ? t.slice(0, 5) : undefined;
}

export type DueState = "overdue" | "today" | "future";

export function dueState(due: string, today: string = localDay()): DueState {
  const day = dueDay(due);
  if (day < today) return "overdue";
  if (day === today) return "today";
  return "future";
}

/**
 * Short relative label: "Today", "Tomorrow", "Yesterday", a weekday within the
 * coming week, "3d ago" within the past week, else "Dec 6" (with the year when
 * it differs from the current one). A time is appended as "09:00".
 */
export function dueLabel(
  due: string,
  today: string = localDay(),
  locale?: string,
): string {
  const day = dueDay(due);
  const diff = daysBetween(today, day);
  let label: string;
  if (diff === 0) label = "Today";
  else if (diff === 1) label = "Tomorrow";
  else if (diff === -1) label = "Yesterday";
  else if (diff > 1 && diff < 7)
    label = parseDay(day).toLocaleDateString(locale ?? "en-US", {
      weekday: "short",
    });
  else if (diff < -1 && diff > -7) label = `${-diff}d ago`;
  else {
    const sameYear = day.slice(0, 4) === today.slice(0, 4);
    label = parseDay(day).toLocaleDateString(locale ?? "en-US", {
      month: "short",
      day: "numeric",
      year: sameYear ? undefined : "numeric",
    });
  }
  const time = dueTime(due);
  return time ? `${label} ${time}` : label;
}

/**
 * Heading for a day in a timeline or agenda: "Today", "Yesterday",
 * "Tomorrow", else "Friday 4 December" (with the year when not current).
 */
export function dayHeading(
  day: string,
  today: string = localDay(),
  locale?: string,
): string {
  const diff = daysBetween(today, day);
  if (diff === 0) return "Today";
  if (diff === -1) return "Yesterday";
  if (diff === 1) return "Tomorrow";
  const d = parseDay(day);
  const part = (o: Intl.DateTimeFormatOptions) =>
    d.toLocaleDateString(locale ?? "en-GB", o);
  const label = `${part({ weekday: "long" })} ${d.getDate()} ${part({ month: "long" })}`;
  return day.slice(0, 4) === today.slice(0, 4)
    ? label
    : `${label} ${d.getFullYear()}`;
}

/** "14:05" for a timestamp, in local time. */
export function clockTime(d: Date): string {
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

/** Day of the week a locale starts on (0 = Sunday, 1 = Monday). */
export function weekStartsOn(locale: string): 0 | 1 | 2 | 3 | 4 | 5 | 6 {
  try {
    const info = new Intl.Locale(locale) as Intl.Locale & {
      getWeekInfo?: () => { firstDay: number };
      weekInfo?: { firstDay: number };
    };
    const week = info.getWeekInfo?.() ?? info.weekInfo;
    if (week?.firstDay !== undefined)
      return (week.firstDay % 7) as 0 | 1 | 2 | 3 | 4 | 5 | 6;
    if (new Intl.Locale(locale).maximize().region === "US") return 0;
  } catch {
    // Unknown locale: Monday, like most of the world.
  }
  return 1;
}

/** Quick choices offered by every date picker, in this order. */
export function dateShortcuts(
  today: string = localDay(),
): { label: string; day: string }[] {
  const dow = parseDay(today).getDay();
  const saturday = addDays(today, (6 - dow + 7) % 7 || 7);
  const monday = addDays(today, (1 - dow + 7) % 7 || 7);
  const out = [
    { label: "Today", day: today },
    { label: "Tomorrow", day: addDays(today, 1) },
    { label: "This weekend", day: saturday },
    { label: "Next week", day: monday },
  ];
  // On Friday "this weekend" is tomorrow+1; on Saturday it is next week's.
  return out.filter((o, i) => out.findIndex((p) => p.day === o.day) === i);
}

/** Replaces the day of a due value and keeps its time, if any. */
export function withDay(due: string | undefined, day: string): string {
  const time = due ? dueTime(due) : undefined;
  return time ? `${day}T${time}` : day;
}

/** A length of time in minutes as "45m", "2h" or "1h 30m". */
export function durationLabel(minutes: number): string {
  const hours = Math.floor(minutes / 60);
  if (!hours) return `${minutes}m`;
  return minutes % 60 ? `${hours}h ${minutes % 60}m` : `${hours}h`;
}

/** A length of time in milliseconds, to the minute. */
export function duration(ms: number): string {
  return durationLabel(Math.round(ms / 60_000));
}

/** Time spent at a glance: "32m" under an hour, else whole hours ("3h"). */
export function roughDuration(ms: number): string {
  const minutes = Math.round(ms / 60_000);
  return minutes < 60 ? `${minutes}m` : `${Math.round(minutes / 60)}h`;
}
