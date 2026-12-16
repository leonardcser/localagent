<script lang="ts">
import { parseDay } from "#lib/domain/dates.ts";
import {
  metricValue,
  type Metric,
  type Statistics,
} from "#lib/domain/statistics.ts";
import DayScrubber from "./DayScrubber.svelte";
import { metricInfo } from "./metrics.ts";
import { formatValue, linePath, scale, tickLabel, x } from "./plot.ts";

let {
  data,
  previous,
  metric,
}: {
  data: Statistics;
  previous: Statistics;
  metric: Metric;
} = $props();
let info = $derived(metricInfo(metric));
const date = new Intl.DateTimeFormat("en-GB", {
  weekday: "short",
  day: "numeric",
  month: "short",
});
const short = new Intl.DateTimeFormat("en-GB", {
  day: "numeric",
  month: "short",
});
const weekday = new Intl.DateTimeFormat("en-GB", { weekday: "short" });
let period = $derived(data.bars.length);
let index = $derived(period - 1);
let daily = $derived(data.bars.map((b) => metricValue(b, metric)));
let ghost = $derived(previous.bars.map((b) => metricValue(b, metric)));
let line = $derived(metric === "habits");
let peak = $derived(Math.max(...[...daily, ...ghost].map((n) => n ?? 0)));
let axis = $derived(scale(metric, peak));
let empty = $derived(line ? !data.total.due && !previous.total.due : !peak);
let labels = $derived(
  Array.from({ length: period === 7 ? 7 : 4 }, (_, i) =>
    period === 7 ? i : Math.round((i * (period - 1)) / 3),
  ),
);
const height = (n: number | null) => `${(100 * (n ?? 0)) / axis.max}%`;
</script>

<!-- The frame never changes with the metric, the range or the data, so
     switching views doesn't move anything below it. -->
<figure class="min-w-0 pt-4">
  <figcaption class="flex flex-wrap justify-between gap-x-4 gap-y-1 text-sm text-fg-muted tabular-nums {empty ? 'invisible' : ''}" aria-live="polite">
    <span class="inline-flex items-center gap-1.5">
      <span class="size-2 rounded-full bg-current {info.tint}"></span>
      {date.format(parseDay(data.bars[index].day))}
      <strong class="font-semibold text-fg">{formatValue(daily[index], metric)}</strong>
      {#if data.won[index]}<span class="inline-flex items-center gap-1 text-success"><span class="size-1 rounded-full bg-current"></span>Won</span>{/if}
    </span>
    <span class="inline-flex items-center gap-1.5">
      {#if line}<span class="w-3 border-t-2 border-dashed border-fg-subtle"></span>{:else}<span class="size-2 rounded-xs bg-fill-strong ring-1 ring-border-strong ring-inset"></span>{/if}
      Previous · {short.format(parseDay(previous.bars[index].day))}
      <strong class="font-medium text-fg">{formatValue(ghost[index], metric)}</strong>
    </span>
  </figcaption>
  <div class="mt-6 mb-8 ml-12 font-mono text-[11px]">
    <div class="relative h-48 rounded-xs focus-within:ring-1 focus-within:ring-accent sm:h-52 {info.tint}">
      {#if empty}
        <div class="absolute inset-x-0 bottom-0 border-t border-border-strong"></div>
        <p class="absolute inset-0 grid place-items-center text-center font-sans text-sm text-fg-muted">
          {info.empty}
        </p>
      {:else}
        {#each axis.ticks as tick}
          <div class="absolute w-full border-t {tick ? 'border-dashed border-border' : 'border-border-strong'}" style:bottom="{100 * tick / axis.max}%">
            <span class="absolute right-full mr-2 -translate-y-1/2 whitespace-nowrap text-fg-subtle">{tickLabel(tick, metric)}</span>
          </div>
        {/each}
        <div class="absolute inset-0 flex">
          {#each daily as n, i}
            <div class="relative h-full flex-1 rounded-xs {i === index ? 'bg-hover' : ''}">
              {#if data.won[i]}<span class="absolute top-full left-1/2 mt-0.5 size-1 -translate-x-1/2 rounded-full bg-success"></span>{/if}
              {#if !line}
                {@const inset = period === 7 ? 'inset-x-[22%]' : period === 30 ? 'inset-x-[14%]' : 'inset-x-[6%]'}
                {#if ghost[i]}<span class="absolute bottom-0 {inset} rounded-t-[3px] bg-fill-strong" style:height={height(ghost[i])}></span>{/if}
                {#if n}<span class="absolute bottom-0 {inset} rounded-t-[3px] bg-current transition-[height] duration-300 ease-out {i === index ? '' : 'opacity-80'}" style:height={height(n)}></span>{/if}
                {#if n && period === 7}
                  <span class="absolute inset-x-0 mb-1 text-center whitespace-nowrap {i === index ? 'font-semibold text-fg' : 'text-fg-muted'}" style:bottom={height(Math.max(n, ghost[i] ?? 0))}>{tickLabel(n, metric)}</span>
                {/if}
              {/if}
            </div>
          {/each}
        </div>
        {#if line}
          <svg class="absolute inset-0 h-full w-full overflow-visible" viewBox="0 0 100 100" preserveAspectRatio="none" fill="none" aria-hidden="true">
            <path d={linePath(ghost, axis.max)} stroke="var(--color-fg-subtle)" stroke-dasharray="4 4" stroke-width="1.5" vector-effect="non-scaling-stroke" />
            <path d={linePath(daily, axis.max)} stroke="currentColor" stroke-width="2" stroke-linejoin="round" vector-effect="non-scaling-stroke" />
          </svg>
          {#each daily as n, i}
            {#if n !== null && (period < 90 || i === index || (daily[i - 1] == null && daily[i + 1] == null))}
              <span class="absolute -translate-x-1/2 translate-y-1/2 rounded-full {i === index ? 'size-3 border-2 border-bg bg-current ring-4 ring-current/15' : period === 7 ? 'size-2 border-2 border-current bg-bg' : 'size-1 bg-current'}"
                style:left="{x(i, period)}%" style:bottom={height(n)}></span>
            {/if}
          {/each}
        {/if}
      {/if}
      {#each labels as i}
        <span class="absolute top-full mt-2 whitespace-nowrap text-fg-subtle {period === 7 ? '-translate-x-1/2' : !i ? '' : i === period - 1 ? '-translate-x-full' : '-translate-x-1/2'} {i === index && !empty ? 'font-semibold text-fg' : ''}"
          style:left={period === 7 || (i && i < period - 1) ? `${x(i, period)}%` : i ? '100%' : '0'}>
          {period === 7 ? weekday.format(parseDay(data.bars[i].day)) : short.format(parseDay(data.bars[i].day))}
        </span>
      {/each}
      {#if !empty}
        <DayScrubber count={period} bind:index label="Inspect day" description="{data.bars[index].day}: {formatValue(daily[index], metric)}{data.won[index] ? ', won' : ''}" />
      {/if}
    </div>
  </div>
</figure>
