<script lang="ts">
import ArrowDown from "@lucide/svelte/icons/arrow-down";
import ArrowUp from "@lucide/svelte/icons/arrow-up";
import { atMinutes } from "#lib/domain/calendar.ts";
import { addDays, duration } from "#lib/domain/dates.ts";
import { consistency, longestRun } from "#lib/domain/day.ts";
import {
  accuracy,
  accuracyLabel,
  blocked,
  spent,
} from "#lib/domain/sessions.ts";
import { wonDays } from "#lib/features/today/day.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { entries } from "#lib/stores/entries.svelte.ts";
import { sessions } from "#lib/stores/sessions.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Card from "#lib/ui/Card.svelte";

const WINDOW = 30;
let today = $derived(clock.today);
let now = $derived(sessions.time);
// A year of days, so the best window and the longest run mean something.
let results = $derived(wonDays(addDays(today, -364)));
let rate = $derived(consistency(results, WINDOW));
let run = $derived(longestRun(results));

const day = (d: string) => atMinutes(d, 0);
let start = $derived(addDays(today, 1 - WINDOW));
let worked = $derived(
  spent(sessions.list, day(start), day(addDays(today, 1)), now),
);
let before = $derived(
  spent(sessions.list, day(addDays(start, -WINDOW)), day(start), now),
);
let planned = $derived(
  blocked(entries.occurrences, day(start), day(addDays(today, 1))),
);
let bestDay = $derived.by(() => {
  let best = 0;
  for (let i = 0; i < WINDOW * 2; i++) {
    const d = addDays(today, -i);
    best = Math.max(
      best,
      spent(sessions.list, day(d), day(addDays(d, 1)), now),
    );
  }
  return best;
});
let estimates = $derived(
  accuracy(tasks.all, day(start), Infinity, (id) => sessions.taskSpent(id)),
);
const percent = (won: number, days: number) =>
  days ? Math.round((won * 100) / days) : 0;
let change = $derived(
  rate.days && rate.previous.days
    ? percent(rate.won, rate.days) -
        percent(rate.previous.won, rate.previous.days)
    : null,
);

$effect(() => {
  void sessions.cover(day(addDays(start, -WINDOW)), day(addDays(today, 1)));
  void entries.cover(day(start), day(addDays(today, 1)));
});
</script>

<!-- The headline is a rate over a rolling window, never a streak to lose. -->
<section aria-label="Insights" class="grid gap-3 sm:grid-cols-3">
  <Card class="flex flex-col gap-1">
    <span class="text-sm text-fg-muted">Days won, last {WINDOW}</span>
    <strong class="text-2xl font-semibold tabular-nums">{rate.days ? `${percent(rate.won, rate.days)}%` : '-'}</strong>
    <span class="flex items-center gap-1 text-sm text-fg-muted tabular-nums">
      {rate.won} of {rate.days} days
      {#if change !== null && change !== 0}
        <span class="ml-1 inline-flex items-center gap-0.5 font-medium {change > 0 ? 'text-habit' : ''}">
          {#if change > 0}<ArrowUp class="size-3" strokeWidth={2.5} />{:else}<ArrowDown class="size-3" strokeWidth={2.5} />{/if}{Math.abs(change)} pts
        </span>
      {/if}
    </span>
  </Card>
  <Card class="flex flex-col gap-1">
    <span class="text-sm text-fg-muted">Time worked, last {WINDOW}</span>
    <strong class="text-2xl font-semibold tabular-nums">{worked ? duration(worked) : '-'}</strong>
    <span class="text-sm text-fg-muted tabular-nums">
      {#if planned}{duration(planned)} planned in blocks{:else if before}{duration(before)} the {WINDOW} before{:else}Start a session from Today{/if}
    </span>
  </Card>
  <Card class="flex flex-col gap-1">
    <span class="text-sm text-fg-muted">Personal bests</span>
    <ul class="flex flex-col gap-0.5 text-sm tabular-nums">
      <li><strong class="font-semibold">{rate.best}</strong> <span class="text-fg-muted">days won in {WINDOW}</span></li>
      <li><strong class="font-semibold">{run}</strong> <span class="text-fg-muted">won in a row</span></li>
      {#if bestDay}<li><strong class="font-semibold">{duration(bestDay)}</strong> <span class="text-fg-muted">worked in a day</span></li>{/if}
    </ul>
  </Card>
  {#if estimates.ratio !== null}
    <p class="text-sm text-fg-muted sm:col-span-3">
      Estimates: across {estimates.items} finished task{estimates.items === 1 ? '' : 's'}, work {accuracyLabel(estimates.ratio)}
      ({duration(estimates.actual)} spent for {duration(estimates.planned)} estimated).
    </p>
  {/if}
</section>
