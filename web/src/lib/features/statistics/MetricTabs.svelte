<script lang="ts">
import ArrowDown from "@lucide/svelte/icons/arrow-down";
import ArrowUp from "@lucide/svelte/icons/arrow-up";
import {
  metricValue,
  type Metric,
  type Statistics,
} from "#lib/domain/statistics.ts";
import { metrics } from "./metrics.ts";
import { change, formatValue } from "./plot.ts";

let {
  data,
  previous,
  selected = $bindable(),
}: { data: Statistics; previous: Statistics; selected: Metric } = $props();
let tabs = $derived(
  metrics.map((m) => ({
    ...m,
    total: formatValue(metricValue(data.total, m.key), m.key),
    change: change(data.total, previous.total, m.key),
  })),
);
let compared = $derived(`than the previous ${data.bars.length} days`);
</script>

<!-- Period totals that pick the chart's series. -->
<div role="group" aria-label="Chart metric" class="grid grid-cols-3 border-b border-border">
  {#each tabs as m}
    {@const active = selected === m.key}
    <button type="button" aria-pressed={active} onclick={() => (selected = m.key)}
      aria-label="{m.title}: {m.total}{m.change ? `, ${m.change.long} ${compared}` : ''}"
      class="relative flex min-w-0 flex-col gap-0.5 rounded-t-md px-1 pt-2 pb-3 text-left transition-colors duration-100 hover:bg-hover sm:px-3">
      <span class="flex items-center gap-1.5 truncate text-sm font-medium {active ? m.tint : 'text-fg-muted'}">
        <m.icon class="size-3.5 shrink-0 max-[380px]:hidden" />{m.title}
      </span>
      <strong class="truncate text-lg font-semibold tracking-tight tabular-nums sm:text-xl {active ? '' : 'text-fg/85'}">{m.total}</strong>
      <!-- Always one line tall, so a missing comparison doesn't resize the tabs. -->
      <span class="flex h-4 items-center gap-0.5 text-xs font-medium text-fg-muted tabular-nums" title={m.change ? `${m.change.long} ${compared}` : undefined}>
        {#if m.change}
          {#if m.change.up}<ArrowUp class="size-3" strokeWidth={2.5} />{:else}<ArrowDown class="size-3" strokeWidth={2.5} />{/if}{m.change.short}
          <span class="font-normal text-fg-subtle max-sm:hidden">&nbsp;vs previous</span>
        {/if}
      </span>
      <span class="absolute inset-x-1 -bottom-px h-0.5 rounded-full bg-current sm:inset-x-3 {m.tint} {active ? '' : 'opacity-0'}"></span>
    </button>
  {/each}
</div>
