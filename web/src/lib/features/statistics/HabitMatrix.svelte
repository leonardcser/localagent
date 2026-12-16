<script lang="ts">
import { parseDay } from "#lib/domain/dates.ts";
import {
  dayLabel,
  share,
  slipped,
  type TrackedHabit,
} from "#lib/domain/habits.ts";
import type { Statistics } from "#lib/domain/statistics.ts";
import HabitReport from "#lib/features/habits/HabitReport.svelte";
import HabitRing from "#lib/features/habits/HabitRing.svelte";
import StreakBadge from "#lib/features/habits/StreakBadge.svelte";
import { lookColor, lookIcon } from "#lib/features/icons/icons.ts";
import DayScrubber from "./DayScrubber.svelte";

let { data }: { data: Statistics } = $props();
const date = new Intl.DateTimeFormat("en-GB", {
  day: "numeric",
  month: "short",
});
const weekday = new Intl.DateTimeFormat("en-GB", { weekday: "short" });
let period = $derived(data.bars.length);
let index = $derived(period - 1);
let selectedDate = $derived(date.format(parseDay(data.bars[index].day)));
let gap = $derived(
  period === 7 ? "gap-2" : period === 30 ? "gap-[3px]" : "gap-px",
);
let report = $state<TrackedHabit>();
</script>

<div class="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-4 sm:grid-cols-[minmax(7rem,11rem)_minmax(0,1fr)_5.5rem_3.5rem_2.5rem]">
  <div class="col-span-2 grid font-mono text-[11px] text-fg-subtle sm:col-span-1 sm:col-start-2 {gap}" style:grid-template-columns="repeat({period}, minmax(0, 1fr))">
    {#if period === 7}
      {#each data.bars as bar, i}
        <span class="text-center {index === i ? 'font-semibold text-fg' : ''}">{weekday.format(parseDay(bar.day))}</span>
      {/each}
    {:else}
      <span class="col-span-full flex justify-between"><span>{date.format(parseDay(data.start))}</span><span>{date.format(parseDay(data.end))}</span></span>
    {/if}
  </div>
  <span class="hidden text-right text-xs font-medium text-fg sm:block">{selectedDate}</span>
  <span class="hidden text-right text-xs text-fg-subtle sm:block">Done</span>
  <span class="hidden text-right text-xs text-fg-subtle sm:block">Streak</span>

  {#each data.rows as row (row.h.id)}
    {@const Icon = lookIcon(row.h.icon)}
    {@const entry = row.days[index]}
    {@const total = row.h.weeklyGoal ? `${row.done} ${row.done === 1 ? 'day' : 'days'}` : `${row.done}/${row.due}`}
    {@const status = entry ? dayLabel(row.h, entry) : 'Off'}
    <button type="button" class="-ml-2 flex min-h-ctl-lg min-w-0 items-center gap-2 rounded-md px-2 text-left transition-colors duration-100 hover:bg-hover max-sm:mt-2" onclick={() => (report = row.h)}>
      <Icon class="size-4 shrink-0" color={lookColor(row.h)} /><span class="truncate font-medium" title={row.h.title}>{row.h.title}</span>
    </button>
    <span class="flex items-center gap-3 text-sm tabular-nums sm:hidden">
      <StreakBadge habit={row.h} day={data.end} /><span class="font-medium">{total}</span>
    </span>
    <div class="relative col-span-2 grid h-7 min-w-0 items-center rounded-xs sm:col-span-1 focus-within:ring-1 focus-within:ring-accent {gap}" style:grid-template-columns="repeat({period}, minmax(0, 1fr))">
      <DayScrubber count={period} bind:index label="Inspect {row.h.title}" description="{data.bars[index].day}: {status}" />
      {#each row.days as e, i}
        <span class="grid aspect-square w-full max-w-7 place-items-center justify-self-center rounded-full {i === index && period < 90 ? 'ring-3 ring-fill-strong' : ''}">
          {#if e}
            <HabitRing value={share(row.h, e)} slip={slipped(row.h, e)} color={lookColor(row.h)} class="size-full" />
          {:else}
            <span class="size-1 rounded-full bg-fill-strong"></span>
          {/if}
        </span>
      {/each}
    </div>
    <span class="hidden truncate text-right text-sm text-fg-muted tabular-nums sm:block" title={status}>{status}</span>
    <span class="hidden text-right text-sm font-medium tabular-nums sm:block">{total}</span>
    <span class="hidden justify-end sm:flex"><StreakBadge habit={row.h} day={data.end} /></span>
  {/each}
</div>

{#if report}<HabitReport habit={report} day={data.end} bind:open={() => !!report, (open) => { if (!open) report = undefined }} />{/if}
