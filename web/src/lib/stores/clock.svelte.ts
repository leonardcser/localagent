import { reportError } from "#lib/api/client.ts";
import { getDayEnd, putDayEnd } from "#lib/api/day.ts";
import { atMinutes, parseMinutes } from "#lib/domain/calendar.ts";
import {
  addDays,
  countedDay,
  DEFAULT_DAY_END,
  localDay,
  parseDay,
  setDayEnd,
} from "#lib/domain/dates.ts";

/** Evening starts here: open habits with a streak turn urgent. */
export const EVENING_HOUR = 18;

/**
 * Local day, hour and time, refreshed by the shell every minute and on wake.
 * `today` is the day that counts, which runs past midnight until the day
 * ends; `date` is the calendar date.
 */
class Clock {
  /** Minutes after midnight the day ends. */
  dayEnd = $state(DEFAULT_DAY_END);
  today = $state(countedDay());
  date = $state(localDay());
  hour = $state(new Date().getHours());
  /** The time, to the minute. */
  now = $state(Date.now());
  /** Past midnight, before the day ends: still the day before. */
  lateNight = $derived(this.today !== this.date);
  evening = $derived(this.hour >= EVENING_HOUR || this.lateNight);

  tick() {
    const now = new Date();
    this.now = now.getTime();
    const today = countedDay(now);
    if (this.today !== today) this.today = today;
    const date = localDay(now);
    if (this.date !== date) this.date = date;
    const hour = now.getHours();
    if (this.hour !== hour) this.hour = hour;
  }

  /** The weekday a late night still counts for, when `day` is that day. */
  stillOn(day: string): string | undefined {
    if (!this.lateNight || day !== this.today) return;
    return parseDay(day).toLocaleDateString("en-GB", { weekday: "long" });
  }

  /** When `day` starts and ends, from day end to day end. */
  span(day: string) {
    return {
      from: atMinutes(day, this.dayEnd),
      to: atMinutes(addDays(day, 1), this.dayEnd),
    };
  }

  async load() {
    try {
      this.apply((await getDayEnd()).dayEnd);
    } catch (err) {
      reportError(err, "Couldn't load when the day ends", () => this.load());
    }
  }

  /** Takes a day end ("HH:MM") the server gave. */
  apply(hhmm: string) {
    const minutes = parseMinutes(hhmm) ?? DEFAULT_DAY_END;
    if (minutes === this.dayEnd) return;
    this.dayEnd = minutes;
    setDayEnd(minutes);
    this.tick();
  }

  async setDayEnd(hhmm: string) {
    this.apply((await putDayEnd(hhmm)).dayEnd);
  }
}

export const clock = new Clock();
