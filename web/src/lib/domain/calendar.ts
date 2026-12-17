// Calendar geometry in local time: which days a view shows, where an item
// sits on a day's hour grid, and how overlapping items share a column.
// Positions are wall-clock minutes (0 to 1440), so a 23 or 25 hour DST day
// still draws as 24 rows and 09:00 is always at the 09:00 line.

import {
  addDays,
  addMonths,
  clockTime,
  dayHeading,
  localDay,
  parseDay,
} from "./dates.ts";

export type CalendarView = "day" | "week" | "month";
export type Weekday = 0 | 1 | 2 | 3 | 4 | 5 | 6;

export const MINUTES_PER_DAY = 1440;

/** The first day of the week containing `day`. */
export function startOfWeek(day: string, weekStart: Weekday): string {
  const dow = parseDay(day).getDay();
  return addDays(day, -((dow - weekStart + 7) % 7));
}

/** The 7 days of the week containing `day`. */
export function weekDays(day: string, weekStart: Weekday): string[] {
  const first = startOfWeek(day, weekStart);
  return Array.from({ length: 7 }, (_, i) => addDays(first, i));
}

/**
 * Whole weeks covering the month of `day`: 4 to 6 rows of 7 days, starting
 * on `weekStart` and padded with days of the neighbouring months.
 */
export function monthGrid(day: string, weekStart: Weekday): string[][] {
  const first = `${day.slice(0, 7)}-01`;
  const last = addDays(addMonths(first, 1), -1);
  const weeks: string[][] = [];
  let start = startOfWeek(first, weekStart);
  while (start <= last) {
    weeks.push(Array.from({ length: 7 }, (_, i) => addDays(start, i)));
    start = addDays(start, 7);
  }
  return weeks;
}

/** Days shown by a time-grid view. */
export function viewDays(
  view: CalendarView,
  anchor: string,
  weekStart: Weekday,
): string[] {
  if (view === "day") return [anchor];
  if (view === "week") return weekDays(anchor, weekStart);
  return monthGrid(anchor, weekStart).flat();
}

/** The anchor one period before (-1) or after (1). */
export function shiftAnchor(
  view: CalendarView,
  anchor: string,
  step: number,
): string {
  if (view === "day") return addDays(anchor, step);
  if (view === "week") return addDays(anchor, 7 * step);
  return addMonths(`${anchor.slice(0, 7)}-01`, step);
}

function monthName(day: string, style: "long" | "short", locale: string) {
  return parseDay(day).toLocaleDateString(locale, { month: style });
}

/**
 * Header title for a period. A week inside one month reads "December 2026";
 * a week across two months "Nov – Dec 2026" (or with both years at a year end),
 * so the title always names the days on screen.
 */
export function periodTitle(
  view: CalendarView,
  anchor: string,
  weekStart: Weekday,
  locale = "en-GB",
): string {
  const year = anchor.slice(0, 4);
  if (view === "day") {
    const d = parseDay(anchor);
    const weekday = d.toLocaleDateString(locale, { weekday: "long" });
    return `${weekday} ${d.getDate()} ${monthName(anchor, "long", locale)} ${year}`;
  }
  if (view === "month") return `${monthName(anchor, "long", locale)} ${year}`;
  const days = weekDays(anchor, weekStart);
  const first = days[0];
  const last = days[6];
  if (first.slice(0, 7) === last.slice(0, 7))
    return `${monthName(first, "long", locale)} ${first.slice(0, 4)}`;
  const a = monthName(first, "short", locale);
  const b = monthName(last, "short", locale);
  if (first.slice(0, 4) === last.slice(0, 4))
    return `${a} – ${b} ${last.slice(0, 4)}`;
  return `${a} ${first.slice(0, 4)} – ${b} ${last.slice(0, 4)}`;
}

/** A short title for a month: "Dec", or "Dec 2025" outside this year. */
export function shortMonthTitle(
  day: string,
  today: string,
  locale = "en-GB",
): string {
  const month = monthName(day, "short", locale);
  const year = day.slice(0, 4);
  return year === today.slice(0, 4) ? month : `${month} ${year}`;
}

/** Epoch ms of local `minutes` past midnight on `day` (1440 is the next midnight). */
export function atMinutes(day: string, minutes: number): number {
  const d = parseDay(day);
  return new Date(
    d.getFullYear(),
    d.getMonth(),
    d.getDate(),
    0,
    minutes,
  ).getTime();
}

/** Wall-clock minutes of `ms` on `day`, clamped to the day (0 to 1440). */
export function minutesOn(ms: number, day: string): number {
  if (ms <= atMinutes(day, 0)) return 0;
  if (ms >= atMinutes(addDays(day, 1), 0)) return MINUTES_PER_DAY;
  const d = new Date(ms);
  return d.getHours() * 60 + d.getMinutes() + d.getSeconds() / 60;
}

/** Rounds to the nearest `step` minutes. */
export function snap(minutes: number, step = 15): number {
  return Math.round(minutes / step) * step;
}

export function clamp(n: number, lo: number, hi: number): number {
  return Math.min(hi, Math.max(lo, n));
}

/** "09:30" for wall-clock minutes. */
export function formatMinutes(minutes: number): string {
  const day = MINUTES_PER_DAY;
  const m = ((Math.round(minutes) % day) + day) % day;
  const h = Math.floor(m / 60);
  return `${String(h).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
}

/** "09:30" to minutes, or null for anything that is not a valid time. */
export function parseMinutes(time: string): number | null {
  const m = /^(\d{1,2}):(\d{2})$/.exec(time.trim());
  if (!m) return null;
  const h = Number(m[1]);
  const min = Number(m[2]);
  if (h > 23 || min > 59) return null;
  return h * 60 + min;
}

/** The local days an interval touches (an end exactly at midnight is excluded). */
export function daysTouched(startMs: number, endMs: number): string[] {
  const days: string[] = [];
  let day = localDay(new Date(startMs));
  const last = localDay(new Date(Math.max(startMs, endMs - 1)));
  while (day <= last) {
    days.push(day);
    day = addDays(day, 1);
  }
  return days;
}

export interface Span {
  id: string;
  start: number;
  end: number;
}

export interface Placed {
  id: string;
  /** Column inside its side-by-side row. */
  col: number;
  /** Columns in the row; the item is 1/cols of the row's width. */
  cols: number;
  /** Cascade level: each level is indented and drawn over the one below. */
  depth: number;
}

/** Items starting less than this many minutes apart sit side by side. */
export const SIDE_BY_SIDE_MINUTES = 30;

/**
 * Overlap layout for one day, like a desktop calendar: items that start
 * together split the width in a row; an item that starts later, while
 * others are still running, cascades over them with an indent, so an item
 * only gives up width where something overlaps it. Touching items (one ends
 * when the next starts) do not overlap. The map's order is the paint order.
 */
export function layoutOverlaps(spans: Span[]): Map<string, Placed> {
  const sorted = [...spans].sort(
    (a, b) => a.start - b.start || b.end - a.end || a.id.localeCompare(b.id),
  );
  interface Row {
    start: number;
    depth: number;
    /** End of each column, and the items in the row. */
    colEnds: number[];
    items: Placed[];
  }
  const rows: Row[] = [];
  const out = new Map<string, Placed>();
  for (const s of sorted) {
    const active = rows.filter((r) => r.colEnds.some((end) => end > s.start));
    let row = active.findLast((r) => s.start - r.start < SIDE_BY_SIDE_MINUTES);
    if (!row) {
      const depth = active.length
        ? Math.max(...active.map((r) => r.depth)) + 1
        : 0;
      row = { start: s.start, depth, colEnds: [], items: [] };
      rows.push(row);
    }
    let col = row.colEnds.findIndex((end) => end <= s.start);
    if (col === -1) col = row.colEnds.length;
    row.colEnds[col] = s.end;
    const placed = { id: s.id, col, cols: 0, depth: row.depth };
    row.items.push(placed);
    for (const p of row.items) p.cols = row.colEnds.length;
    out.set(s.id, placed);
  }
  return out;
}

/**
 * When an occurrence happens, in words: "Today, 09:00 – 10:00", or
 * "Friday 4 December – Sunday 6 December" for whole days.
 */
export function spanLabel(
  o: { start: number; end: number; startOn?: string; endOn?: string },
  today: string = localDay(),
): string {
  if (o.startOn && o.endOn) {
    const last = addDays(o.endOn, -1);
    const first = dayHeading(o.startOn, today);
    return last > o.startOn ? `${first} – ${dayHeading(last, today)}` : first;
  }
  const a = new Date(o.start);
  const b = new Date(o.end);
  const day = localDay(a);
  const end = localDay(new Date(o.end - 1));
  const from = `${dayHeading(day, today)}, ${clockTime(a)}`;
  return end === day
    ? `${from} – ${clockTime(b)}`
    : `${from} – ${dayHeading(end, today)}, ${clockTime(b)}`;
}

/**
 * The first start at or after `from`, on a quarter hour, where `minutes` fit
 * before `until` without overlapping `busy` spans; null when nothing fits.
 */
export function nextFree(
  busy: { start: number; end: number }[],
  from: number,
  minutes: number,
  until: number,
): number | null {
  const step = 15 * 60_000;
  const length = minutes * 60_000;
  let start = Math.ceil(from / step) * step;
  const sorted = busy.toSorted((a, b) => a.start - b.start);
  for (const b of sorted) {
    if (b.end <= start) continue;
    if (b.start >= start + length) break;
    start = Math.ceil(b.end / step) * step;
  }
  return start + length <= until ? start : null;
}
