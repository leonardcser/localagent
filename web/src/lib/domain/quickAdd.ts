// Natural-language quick add: "Essay mon by fri #school !high" becomes a task
// titled "Essay", planned for next Monday, with a deadline next Friday, tagged
// school and high priority. Metadata is only read from the end of the text
// (after the last plain word), so a title like "Read Monday notes" stays as
// typed. A URL anywhere becomes the task's link.

import type { Priority } from "#lib/api/types.ts";
import { addDays, addMonths, localDay, parseDay } from "./dates.ts";

export interface QuickAdd {
  title: string;
  /** The day it is planned for. */
  due?: string;
  /** The day it must be done by, from "by <date>" or "due <date>". */
  deadline?: string;
  tags: string[];
  priority: Priority;
  rrule?: string;
  url?: string;
}

const WEEKDAYS = [
  "sunday",
  "monday",
  "tuesday",
  "wednesday",
  "thursday",
  "friday",
  "saturday",
];
const RRULE_DAYS = ["SU", "MO", "TU", "WE", "TH", "FR", "SA"];
const MONTHS = [
  "jan",
  "feb",
  "mar",
  "apr",
  "may",
  "jun",
  "jul",
  "aug",
  "sep",
  "oct",
  "nov",
  "dec",
];

/** "fri", "friday" -> 5; also accepts 3-letter and longer prefixes. */
function weekday(word: string): number {
  if (word.length < 3) return -1;
  return WEEKDAYS.findIndex((d) => d.startsWith(word));
}

function month(word: string): number {
  if (word.length < 3) return -1;
  return MONTHS.findIndex((m) => word.startsWith(m));
}

/** The next `dow` strictly after today. */
function nextWeekday(today: string, dow: number): string {
  const diff = (dow - parseDay(today).getDay() + 7) % 7 || 7;
  return addDays(today, diff);
}

/** A day-month date, this year or next year if it already passed. */
function dayMonth(
  today: string,
  d: number,
  m: number,
  y?: number,
): string | undefined {
  if (m < 0 || m > 11 || d < 1 || d > 31) return undefined;
  let year = y ?? Number(today.slice(0, 4));
  if (year < 100) year += 2000;
  const date = new Date(year, m, d);
  if (date.getMonth() !== m) return undefined;
  let day = localDay(date);
  if (y === undefined && day < today) day = localDay(new Date(year + 1, m, d));
  return day;
}

const UNITS: Record<string, "DAILY" | "WEEKLY" | "MONTHLY" | "YEARLY"> = {
  day: "DAILY",
  days: "DAILY",
  week: "WEEKLY",
  weeks: "WEEKLY",
  month: "MONTHLY",
  months: "MONTHLY",
  year: "YEARLY",
  years: "YEARLY",
};

function shift(today: string, n: number, unit: string): string | undefined {
  switch (UNITS[unit]) {
    case "DAILY":
      return addDays(today, n);
    case "WEEKLY":
      return addDays(today, 7 * n);
    case "MONTHLY":
      return addMonths(today, n);
    case "YEARLY":
      return addMonths(today, 12 * n);
  }
}

const PRIORITIES: Record<string, Priority> = {
  "!": "high",
  "!high": "high",
  "!h": "high",
  "!1": "high",
  "!medium": "medium",
  "!med": "medium",
  "!m": "medium",
  "!2": "medium",
  "!low": "low",
  "!l": "low",
  "!3": "low",
};

/** Words that turn the date phrase after them into a deadline. */
const DEADLINE_WORDS = new Set(["by", "due"]);

interface Match {
  /** Number of words consumed, counted back from the end. */
  size: number;
  apply: (out: QuickAdd) => void;
}

/** Tries to read one piece of metadata ending at `words[end]`. */
function matchAt(
  words: string[],
  end: number,
  today: string,
  knownTags: string[],
): Match | null {
  const w = words[end].toLowerCase();
  const prev = end > 0 ? words[end - 1].toLowerCase() : "";
  const prev2 = end > 1 ? words[end - 2].toLowerCase() : "";

  const priority = PRIORITIES[w];
  if (priority) return { size: 1, apply: (o) => (o.priority = priority) };

  if (w.length > 1 && w.startsWith("#")) {
    const raw = words[end].slice(1).replaceAll("/", "::");
    const known = knownTags.find((t) => t.toLowerCase() === raw.toLowerCase());
    const tag = known ?? raw;
    return {
      size: 1,
      apply: (o) => void (o.tags.includes(tag) || o.tags.unshift(tag)),
    };
  }

  // Recurrence: "daily", "every month", "every 2 weeks", "every friday".
  const simple: Record<string, string> = {
    daily: "FREQ=DAILY",
    weekly: "FREQ=WEEKLY",
    monthly: "FREQ=MONTHLY",
    yearly: "FREQ=YEARLY",
    weekdays: "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR",
  };
  if (simple[w] && prev !== "every")
    return { size: 1, apply: (o) => (o.rrule = simple[w]) };
  if (prev === "every") {
    if (UNITS[w]) {
      const rule = `FREQ=${UNITS[w]}`;
      return { size: 2, apply: (o) => (o.rrule = rule) };
    }
    if (w === "weekday" || w === "weekdays")
      return { size: 2, apply: (o) => (o.rrule = simple.weekdays) };
    const dow = weekday(w);
    if (dow >= 0)
      return {
        size: 2,
        apply: (o) => {
          o.rrule = `FREQ=WEEKLY;BYDAY=${RRULE_DAYS[dow]}`;
          o.due ??= nextWeekday(today, dow);
        },
      };
  }
  if (prev2 === "every" && /^\d+$/.test(prev) && UNITS[w]) {
    const n = Number(prev);
    const rule = n > 1 ? `FREQ=${UNITS[w]};INTERVAL=${n}` : `FREQ=${UNITS[w]}`;
    return { size: 3, apply: (o) => (o.rrule = rule) };
  }

  const date = datePhrase(words, end, today);
  if (!date) return null;
  const { day, size } = date;
  if (DEADLINE_WORDS.has(words[end - size]?.toLowerCase() ?? ""))
    return { size: size + 1, apply: (o) => (o.deadline = day) };
  return { size, apply: (o) => (o.due = day) };
}

interface DatePhrase {
  day: string;
  /** Number of words consumed, counted back from the end. */
  size: number;
}

/** Tries to read a date phrase ("fri", "in 3 days", "dec 25") ending at `words[end]`. */
function datePhrase(
  words: string[],
  end: number,
  today: string,
): DatePhrase | null {
  const w = words[end].toLowerCase();
  const prev = end > 0 ? words[end - 1].toLowerCase() : "";
  const prev2 = end > 1 ? words[end - 2].toLowerCase() : "";
  const at = (day: string | undefined, size: number): DatePhrase | null =>
    day ? { day, size } : null;

  if (w === "today" || w === "tod") return at(today, 1);
  if (w === "tomorrow" || w === "tmr" || w === "tom")
    return at(addDays(today, 1), 1);
  if (prev === "next" && w === "week") return at(nextWeekday(today, 1), 2);
  if (prev === "next" && w === "month") {
    const first = addMonths(`${today.slice(0, 7)}-01`, 1);
    return at(first, 2);
  }
  if (prev2 === "in" && /^\d+$/.test(prev) && UNITS[w])
    return at(shift(today, Number(prev), w), 3);
  if (/^\d{4}-\d{2}-\d{2}$/.test(w)) {
    const [y, m, d] = w.split("-").map(Number);
    return at(dayMonth(today, d, m - 1, y), 1);
  }
  // 25.12 or 25.12.2027 (day first, as in Switzerland).
  const dotted = w.match(/^(\d{1,2})\.(\d{1,2})\.?(\d{2}|\d{4})?$/);
  if (dotted)
    return at(
      dayMonth(
        today,
        Number(dotted[1]),
        Number(dotted[2]) - 1,
        dotted[3] ? Number(dotted[3]) : undefined,
      ),
      1,
    );
  // "dec 25" or "25 dec".
  if (/^\d{1,2}$/.test(w) && month(prev) >= 0)
    return at(dayMonth(today, Number(w), month(prev)), 2);
  if (month(w) >= 0 && /^\d{1,2}$/.test(prev))
    return at(dayMonth(today, Number(prev), month(w)), 2);
  const dow = weekday(w);
  if (dow >= 0) {
    if (prev === "next") return at(addDays(nextWeekday(today, dow), 7), 2);
    return at(nextWeekday(today, dow), 1);
  }
  return null;
}

const URL_RE = /\bhttps?:\/\/\S+/i;

/** Parses quick-add text. `today` is the local day; `knownTags` keep their spelling. */
export function parseQuickAdd(
  text: string,
  today: string = localDay(),
  knownTags: string[] = [],
): QuickAdd {
  const out: QuickAdd = { title: "", tags: [], priority: "none" };
  let rest = text;
  const url = rest.match(URL_RE);
  if (url) {
    out.url = url[0].replace(/[).,]+$/, "");
    rest = rest.replace(url[0], " ");
  }

  const words = rest.trim().split(/\s+/).filter(Boolean);
  let end = words.length - 1;
  // Keep at least one word of title unless only a link was typed.
  while (end >= 0) {
    const m = matchAt(words, end, today, knownTags);
    if (!m || (end - m.size < 0 && !out.url)) break;
    m.apply(out);
    end -= m.size;
  }
  out.title = words.slice(0, end + 1).join(" ");
  // A repeating task needs a first occurrence.
  if (out.rrule && !out.due) out.due = today;
  if (!out.title && out.url) out.title = linkTitle(out.url);
  return out;
}

/** A readable title for a bare link: host and path without the scheme. */
export function linkTitle(url: string): string {
  try {
    const u = new URL(url);
    const path = u.pathname === "/" ? "" : u.pathname.replace(/\/$/, "");
    return `${u.hostname.replace(/^www\./, "")}${path}`;
  } catch {
    return url;
  }
}

/** True when the parse found anything beyond the title. */
export function hasMetadata(q: QuickAdd): boolean {
  return !!(
    q.due ||
    q.deadline ||
    q.tags.length ||
    q.priority !== "none" ||
    q.rrule ||
    q.url
  );
}

/** "example.com" for a link, without "www.". */
export function linkHost(url: string): string {
  try {
    return new URL(url).hostname.replace(/^www\./, "");
  } catch {
    return url;
  }
}
