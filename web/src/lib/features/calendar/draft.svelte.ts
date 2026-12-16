import {
  atMinutes,
  MINUTES_PER_DAY,
  parseMinutes,
} from "#lib/domain/calendar.ts";
import { addDays, clockTime, localDay } from "#lib/domain/dates.ts";

/** Where a draft starts: a day (all day), or a stretch of time. */
export type Slot = { day: string } | { start: number; end: number };

/** When an entry happens: a stretch of time, or whole days with an exclusive end. */
export type Span =
  | { startAt: number; endAt: number }
  | { startOn: string; endOn: string };

export type Mode = "event" | "task" | "block";
const MODE_KEY = "calendar-create-mode";

function preferredMode(): Mode {
  const mode = localStorage.getItem(MODE_KEY);
  return mode === "task" || mode === "block" ? mode : "event";
}

/**
 * The when of an entry or a task as the form edits it: a day with a time
 * range, or whole days from `day` through `lastDay`. A task's due is the day
 * with `from` as its time, or the day alone when all day.
 */
export class Schedule {
  day = $state("");
  lastDay = $state("");
  from = $state("");
  to = $state("");
  allDay = $state(false);

  constructor(when: Slot | Span) {
    if ("startOn" in when) {
      this.setDays(when.startOn, addDays(when.endOn, -1));
    } else if ("day" in when) {
      this.setDays(when.day, when.day);
    } else {
      const [start, end] =
        "start" in when ? [when.start, when.end] : [when.startAt, when.endAt];
      this.day = localDay(new Date(start));
      this.lastDay = this.day;
      this.from = clockTime(new Date(start));
      this.to = clockTime(new Date(end));
    }
  }

  private setDays(first: string, last: string) {
    this.day = first;
    this.lastDay = last;
    this.from = "09:00";
    this.to = "10:00";
    this.allDay = true;
  }

  get overnight() {
    return !this.allDay && !!this.to && !!this.from && this.to <= this.from;
  }

  /** The span as saved, or null while the fields don't make one. */
  get span(): Span | null {
    if (!this.day) return null;
    if (this.allDay) {
      const last = this.lastDay > this.day ? this.lastDay : this.day;
      return { startOn: this.day, endOn: addDays(last, 1) };
    }
    const a = parseMinutes(this.from);
    const b = parseMinutes(this.to);
    if (a === null || b === null) return null;
    const startAt = atMinutes(this.day, a);
    const endAt = atMinutes(
      this.day,
      b + (this.overnight ? MINUTES_PER_DAY : 0),
    );
    return endAt > startAt ? { startAt, endAt } : null;
  }

  /** A task's local due value. */
  get due(): string {
    return this.allDay ? this.day : `${this.day}T${this.from}`;
  }
}

export class CalendarDraft extends Schedule {
  mode = $state<Mode>("event");
  title = $state("");
  notes = $state("");
  location = $state("");
  rrule = $state<string | null>(null);
  calendarId = $state("");

  constructor(slot: Slot) {
    super(slot);
    this.mode = "day" in slot ? "task" : preferredMode();
  }

  switchMode(mode: Mode) {
    this.mode = mode;
    localStorage.setItem(MODE_KEY, mode);
    // Time blocks are always timed.
    if (mode === "block") this.allDay = false;
  }

  get label() {
    return this.title.trim() || `New ${this.mode}`;
  }
}
