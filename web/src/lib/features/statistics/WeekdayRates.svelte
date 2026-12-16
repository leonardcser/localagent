<script lang="ts">
import { weekdays } from "#lib/domain/habits.ts";
import { type Statistics, weekdayRates } from "#lib/domain/statistics.ts";

let { data }: { data: Statistics } = $props();
let days = $derived(weekdayRates(data.bars));
let rates = $derived(days.flatMap((d) => (d.rate === null ? [] : [d.rate])));
let best = $derived(rates.length > 1 ? Math.max(...rates) : null);
let worst = $derived(rates.length > 1 ? Math.min(...rates) : null);
</script>

<section class="flex h-full min-w-0 flex-col">
  <h2 class="font-semibold">By weekday</h2>
  <p class="mt-0.5 mb-4 text-sm text-fg-muted">
    {#if best !== null && best !== worst}
      Strongest on {weekdays[days.findIndex((d) => d.rate === best)]}, weakest on {weekdays[days.findIndex((d) => d.rate === worst)]}
    {:else if rates.length}Daily habits done on each weekday
    {:else}No daily habits scheduled in this period{/if}
  </p>
  <ul class="flex flex-1 flex-col justify-around gap-2 text-sm tabular-nums">
    {#each days as d, i}
      <li class="grid grid-cols-[2rem_minmax(0,1fr)_5.5rem] items-center gap-3" aria-label="{weekdays[i]}: {d.rate === null ? 'nothing scheduled' : `${d.rate}%, ${d.done} of ${d.due}`}">
        <span class="font-mono text-[11px] text-fg-subtle" aria-hidden="true">{weekdays[i]}</span>
        <span class="h-5 overflow-hidden rounded-xs bg-fill" aria-hidden="true">
          {#if d.rate}<span class="block h-full rounded-xs bg-habit-fill transition-[width] duration-300 ease-out {d.rate === worst && best !== worst ? 'opacity-55' : ''}" style:width="{d.rate}%"></span>{/if}
        </span>
        <span class="text-right" aria-hidden="true">
          {#if d.rate === null}<span class="text-fg-subtle">-</span>
          {:else}<strong class="font-medium">{d.rate}%</strong> <span class="text-xs text-fg-subtle">{d.done}/{d.due}</span>{/if}
        </span>
      </li>
    {/each}
  </ul>
</section>
