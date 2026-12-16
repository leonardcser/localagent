<script lang="ts">
import { onMount } from "svelte";
import { atMinutes } from "#lib/domain/calendar.ts";
import { addDays } from "#lib/domain/dates.ts";
import {
  type Period,
  scheduledTime,
  statistics,
} from "#lib/domain/statistics.ts";
import RingLegend from "#lib/features/habits/RingLegend.svelte";
import Insights from "#lib/features/review/Insights.svelte";
import HabitMatrix from "#lib/features/statistics/HabitMatrix.svelte";
import ActivityChart from "#lib/features/statistics/ActivityChart.svelte";
import PeriodNav from "#lib/features/statistics/PeriodNav.svelte";
import PeriodSummary from "#lib/features/statistics/PeriodSummary.svelte";
import { clock } from "#lib/stores/clock.svelte.ts";
import { entries } from "#lib/stores/entries.svelte.ts";
import { habits } from "#lib/stores/habits.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import ListSection from "#lib/ui/ListSection.svelte";
import Page from "#lib/ui/Page.svelte";

let period = $state<Period>(7);
let offset = $state(0);
let end = $derived(addDays(clock.today, -offset * period));
let loading = $state(true);
let ready = $derived(tasks.loaded && habits.loaded && entries.loaded);
// The current period and the one before it, to compare.
let window = $derived([
  atMinutes(addDays(end, 1 - 2 * period), 0),
  atMinutes(addDays(end, 1), 0),
] as const);
async function load() {
  loading = true;
  await Promise.all([tasks.load(), habits.load(), entries.cover(...window)]);
  loading = false;
}
onMount(() => {
  void load();
});
$effect(() => {
  void entries.cover(...window);
});
let scheduled = $derived(scheduledTime(entries.byId, entries.occurrences));

function summarize(day: string) {
  return statistics(
    tasks.all,
    habits.all,
    scheduled,
    habits.target,
    tasks.focusTarget,
    day,
    period,
    clock.today,
  );
}
let data = $derived(summarize(end));
let previous = $derived(summarize(addDays(end, -period)));
</script>

<svelte:head><title>Trends · localagent</title></svelte:head>

<Page title="Trends" width="full">
  {#snippet actions()}
    {#if offset}<Button variant="ghost" onclick={()=>offset=0}>Latest</Button>{/if}
  {/snippet}
  {#if ready}<div class="px-gutter"><Insights /></div>{/if}
  <div class="px-gutter"><PeriodNav bind:period bind:offset start={data.start} {end} /></div>
  {#if !ready && loading}
    <p class="px-gutter text-fg-muted" role="status">Loading statistics…</p>
  {:else if !ready || habits.failed}
    <div class="flex items-center justify-between gap-2 px-gutter"><p>Couldn’t load statistics.</p><Button onclick={load}>Retry</Button></div>
  {:else}
    <div class="px-gutter"><ActivityChart {data} {previous} /></div>
    <ListSection title="Habits">
      {#snippet actions()}<span class="max-sm:hidden"><RingLegend /></span>{/snippet}
      <div class="px-gutter pt-2">
        {#if data.rows.length}<HabitMatrix {data} />
        {:else}<p class="py-4 text-sm text-fg-muted">No habits scheduled in this period.</p>{/if}
      </div>
    </ListSection>
    <ListSection title="Summary">
      <div class="px-gutter"><PeriodSummary {data} {previous} target={habits.target} /></div>
    </ListSection>
  {/if}
</Page>
