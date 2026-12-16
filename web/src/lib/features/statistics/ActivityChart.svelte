<script lang="ts">
import type { Metric, Statistics } from "#lib/domain/statistics.ts";
import DailyChart from "./DailyChart.svelte";
import HourGrid from "./HourGrid.svelte";
import MetricTabs from "./MetricTabs.svelte";
import WeekdayRates from "./WeekdayRates.svelte";

let { data, previous }: { data: Statistics; previous: Statistics } = $props();
let selected = $state<Metric>("tasks");
</script>

<section aria-label="Activity" class="flex flex-col">
  <MetricTabs {data} {previous} bind:selected />
  <div class="grid gap-x-8 xl:grid-cols-[minmax(0,1.6fr)_minmax(0,1fr)]">
    <DailyChart {data} {previous} metric={selected} />
    <!-- Both panels share one cell, sized by the taller, so switching
         metrics never moves the sections below. -->
    <div class="grid border-border pt-5 max-xl:border-t xl:border-l xl:pl-8 [&>*]:col-start-1 [&>*]:row-start-1">
      <div class="h-full {selected === 'habits' ? '' : 'invisible'}" inert={selected !== 'habits'}><WeekdayRates {data} /></div>
      <div class={selected === 'habits' ? 'invisible' : ''} inert={selected === 'habits'}><HourGrid {data} metric={selected === 'time' ? 'time' : 'tasks'} /></div>
    </div>
  </div>
</section>
