import { localDay } from "#lib/domain/dates.ts";

/** Evening starts here: open habits with a streak turn urgent. */
export const EVENING_HOUR = 18;

/** Local day, hour and time, refreshed by the shell every minute and on wake. */
class Clock {
  today = $state(localDay());
  hour = $state(new Date().getHours());
  /** The time, to the minute. */
  now = $state(Date.now());
  evening = $derived(this.hour >= EVENING_HOUR);

  tick() {
    const now = new Date();
    this.now = now.getTime();
    const day = localDay(now);
    if (this.today !== day) this.today = day;
    const hour = now.getHours();
    if (this.hour !== hour) this.hour = hour;
  }
}

export const clock = new Clock();
