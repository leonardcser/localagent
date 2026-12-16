import {
  consistency,
  dayResults,
  daysBetweenInclusive,
  focusScore,
  isWon,
  winShare,
} from "#lib/domain/day.ts";
import { addDays } from "#lib/domain/dates.ts";
import { dayScore } from "#lib/domain/habits.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { habits } from "#lib/stores/habits.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";

/** How a day stands toward being won: its habits and its focus tasks. */
export function dayStatus(day: string) {
  const habit = dayScore(habits.all, day, clock.today, habits.target);
  const focus = focusScore(tasks.all, day, tasks.focusTarget);
  return {
    habits: habit,
    focus,
    won: isWon(habit, focus),
    share: winShare(habit, focus),
  };
}
export type DayStatus = ReturnType<typeof dayStatus>;

/** Whether each day from `from` through today was won; null when there was
 * nothing to win. */
export function wonDays(from: string): (boolean | null)[] {
  const today = clock.today;
  return dayResults(
    daysBetweenInclusive(from, today),
    (d) => dayScore(habits.all, d, today, habits.target),
    tasks.all,
    tasks.focusTarget,
  );
}

class DayStanding {
  status = $derived(dayStatus(clock.today));
  /** Days won over the last 30, against the 30 before. */
  consistency = $derived(consistency(wonDays(addDays(clock.today, -59)), 30));
}

/** Today's standing, shared by the shell and the Today page. */
export const dayStanding = new DayStanding();
