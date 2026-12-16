<script lang="ts">
import Check from "@lucide/svelte/icons/check";
import TreePalm from "@lucide/svelte/icons/tree-palm";
import type { dayScore } from "#lib/domain/habits.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { cn } from "#lib/ui/cn.ts";
import HabitRing from "./HabitRing.svelte";

let {
  day,
  score,
  off,
  selected,
  weekday,
  badge = false,
  onclick,
  class: className,
}: {
  day: string;
  score?: ReturnType<typeof dayScore>;
  /** A day off for every habit: excused, not missed. */
  off: boolean;
  selected: boolean;
  /** A weekday label above the ring (the week strip). */
  weekday?: string;
  /** Mark a daily win (target reached) with a check. */
  badge?: boolean;
  onclick: () => void;
  class?: string;
} = $props();
let past = $derived(day <= clock.today);
let tracked = $derived(!!score?.total && past);
</script>

<!-- A day in the week strip or the month calendar: its ring fills with the
     share of daily habits done. -->
<button type="button" disabled={!past} aria-current={day === clock.today ? 'date' : undefined} aria-pressed={selected}
  aria-label="{day}{off ? ', day off' : tracked ? `, ${score?.percent}%` : ''}" {onclick}
  class={cn("flex flex-col items-center justify-center gap-1.5 rounded-lg tabular-nums transition-colors duration-100 disabled:opacity-45", selected ? "bg-habit-fill/12 text-habit" : "enabled:hover:bg-hover", className)}>
  {#if weekday}
    <span class="text-xs {selected ? 'font-semibold' : day === clock.today ? 'font-semibold text-accent' : 'font-medium text-fg-muted'}">{weekday}</span>
  {/if}
  <HabitRing value={tracked && score ? score.percent / 100 : 0} class="size-9 text-sm font-semibold {tracked ? '' : '[--track:transparent]'} {off ? 'text-habit' : ''}">
    {#if off}<TreePalm class="size-4" />
    {:else}
      {Number(day.slice(-2))}
      {#if badge && tracked && score?.reached}
        <span aria-hidden="true" class="absolute -right-0.5 -bottom-0.5 grid size-3.5 place-items-center rounded-full bg-habit-fill text-accent-fg ring-2 ring-bg">
          <Check class="size-2.5" strokeWidth={3.5} />
        </span>
      {/if}
    {/if}
  </HabitRing>
</button>
