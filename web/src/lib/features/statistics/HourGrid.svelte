<script lang="ts">
import { weekdays } from "#lib/domain/habits.ts";
import { duration } from "#lib/domain/dates.ts";
import type { Statistics } from "#lib/domain/statistics.ts";

let { data, metric }: { data: Statistics; metric: "tasks" | "time" } = $props();
let tint = $derived(metric === "time" ? "text-block" : "text-accent");
let values = $derived(
  data.hours.flatMap((row) => row.map((cell) => cell[metric])),
);
let max = $derived(Math.max(...values));
let index = $derived(values.indexOf(max));
let byDay = $derived(
  data.hours.map((row) => row.reduce((sum, cell) => sum + cell[metric], 0)),
);
let byHour = $derived(
  data.hours[0].map((_, h) =>
    data.hours.reduce((sum, row) => sum + row[h][metric], 0),
  ),
);
let peakDay = $derived(Math.max(1, ...byDay));
let peakHour = $derived(Math.max(1, ...byHour));
function navigate(e: KeyboardEvent, i: number) {
  const step = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: 12, ArrowUp: -12 }[
    e.key
  ];
  if (!step) return;
  e.preventDefault();
  const cell = e.currentTarget as HTMLButtonElement;
  cell.parentElement?.querySelectorAll("button")[i + step]?.focus();
}
function description(i: number) {
  const hour = (i % 12) * 2;
  const n = values[i];
  return `${weekdays[Math.floor(i / 12)]} ${hour}:00 - ${hour + 2}:00 · ${metric === "time" ? duration(n) + " scheduled" : n + " task" + (n === 1 ? "" : "s") + " done"}`;
}
</script>

<section class="min-w-0">
  <h2 class="font-semibold">Time of day</h2>
  <p class="mt-0.5 mb-4 text-sm text-fg-muted tabular-nums" aria-live="polite">{max ? description(index) : metric === 'time' ? 'Nothing scheduled in this period' : 'No tasks completed in this period'}</p>
  <div class="grid grid-cols-[2rem_repeat(12,minmax(0,1fr))_12%] gap-[3px] font-mono text-[11px] text-fg-subtle">
    <span></span>
    {#each byHour as total,h}
      <span class="flex h-8 items-end {tint}" title="{h*2}:00 - {h*2+2}:00 · {metric==='time' ? duration(total) : total + ' tasks'}">
        <span class="w-full rounded-t-xs bg-current {h===index%12 ? '' : 'opacity-45'}" style:height="{total*100/peakHour}%"></span>
      </span>
    {/each}
    <span></span>
    {#each weekdays as day,d}
      <span class="self-center {Math.floor(index/12)===d && max ? 'font-semibold text-fg' : ''}">{day}</span>
      {#each data.hours[d] as _,h}
        {@const i = d*12+h}
        <button type="button" tabindex={i===index?0:-1} onkeydown={e=>navigate(e,i)} aria-label={description(i)}
          class="relative h-5 rounded-[2px] bg-fill outline-offset-1 sm:h-6 {index===i && max ? 'outline outline-fg-muted':''} {tint}"
          onpointerenter={()=>index=i} onfocus={()=>index=i} onclick={()=>index=i}>
          <span class="absolute inset-0 rounded-[inherit] bg-current" style:opacity={values[i] ? .14+.86*values[i]/max : 0}></span>
        </button>
      {/each}
      <span class="flex items-center {tint}" title="{day} · {metric==='time' ? duration(byDay[d]) : byDay[d] + ' tasks'}">
        <span class="h-full rounded-r-xs bg-current {Math.floor(index/12)===d ? '' : 'opacity-45'}" style:width="{byDay[d]*100/peakDay}%"></span>
      </span>
    {/each}
    <span></span>
    {#each Array(6) as _,i}<span class="col-span-2 mt-1">{i*4}h</span>{/each}
  </div>
  <div class="mt-3 flex flex-wrap items-center justify-between gap-2 text-xs text-fg-subtle tabular-nums">
    <span>Bars show totals by day and hour</span>
    {#if max}
      <span class="flex items-center gap-1">0 {#each [.1,.3,.5,.75,1] as n}<span class="size-2.5 rounded-xs bg-current {tint}" style:opacity={n}></span>{/each}{metric==='tasks'?max:duration(max)}</span>
    {/if}
  </div>
</section>
