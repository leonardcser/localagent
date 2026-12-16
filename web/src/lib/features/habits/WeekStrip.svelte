<script lang="ts">
import { weekDays } from "#lib/domain/calendar.ts";
import { dayScore, weekdays } from "#lib/domain/habits.ts";
import { habits } from "#lib/stores/habits.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { allOffOn } from "./context.ts";
import DayRing from "./DayRing.svelte";

let { day, select }: { day: string; select: (day: string) => void } = $props();
let week = $derived(weekDays(day, 1));
</script>

<div class="grid grid-cols-7 gap-1" aria-label="Week beginning {week[0]}">
  {#each week as d, i (d)}
    <DayRing day={d} weekday={weekdays[i]} class="py-2" badge selected={d === day} onclick={() => select(d)}
      score={dayScore(habits.all, d, clock.today, habits.target)} off={!!allOffOn(d)} />
  {/each}
</div>
