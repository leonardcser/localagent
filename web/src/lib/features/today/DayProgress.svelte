<script lang="ts">
import type { ComponentProps } from "svelte";
import Flame from "@lucide/svelte/icons/flame";
import { atStake, progress, scheduled, weekScore } from "#lib/domain/habits.ts";
import { habits } from "#lib/stores/habits.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import EmptyPrompt from "#lib/ui/EmptyPrompt.svelte";
import { dayStatus } from "./day.svelte.ts";
import ProgressBar from "./ProgressBar.svelte";

let {
  day,
  plan,
}: {
  day: string;
  /** Opens day planning, offered while the day has no focus tasks. */
  plan?: () => void;
} = $props();
let today = $derived(clock.today);
let due = $derived(habits.all.filter((h) => scheduled(h, day)));
let fixed = $derived(due.filter((h) => !h.weeklyGoal));
let status = $derived(dayStatus(day));
let score = $derived(status.habits);
let focus = $derived(status.focus);
let weekly = $derived(
  weekScore(
    due.filter((h) => h.weeklyGoal),
    day,
    today,
  ),
);
// A day with only weekly goals tracks the week instead.
let useWeek = $derived(!score.total && !focus.total && !!weekly.total);
// Open habits whose streak ends tonight unless checked in, called out in
// the evening of a day not yet won.
let stakes = $derived(
  day === today && clock.evening && !status.won
    ? fixed.filter((h) => atStake(h, day, today)).length
    : 0,
);
let partial = $derived(
  fixed
    .map((h) => progress(h, day))
    .filter((e) => e.amount > 0 && e.amount < e.goal)
    .map((e) => e.amount / e.goal)
    .sort((a, b) => b - a),
);
let any = $derived(score.total || focus.total || weekly.total);
</script>

{#snippet meter(value: string, bar: ComponentProps<typeof ProgressBar>)}
  <div class="flex flex-col gap-1.5">
    <div class="flex items-baseline justify-between"><span class="text-sm text-fg-muted">{bar.label}</span><span class="text-lg font-semibold tabular-nums">{value}</span></div>
    <ProgressBar {...bar} />
  </div>
{/snippet}

{#if any || plan}
  <section aria-label="Progress" class="flex flex-col gap-4">
    {#if useWeek}
      {@render meter(`${weekly.done}/${weekly.total}`, { label: "Weekly goals", done: weekly.done, total: weekly.total, required: weekly.total })}
    {:else}
      {#if score.total}
        {@render meter(`${score.percent}%`, { label: "Habits", done: score.done, total: score.total, required: score.required, partial })}
      {/if}
      {#if focus.total}
        {@render meter(`${focus.done}/${focus.total}`, { label: "Focus", tone: "focus", done: focus.done, total: focus.total, required: focus.needed })}
      {:else if plan && day >= today}
        <EmptyPrompt label="Pick up to 3 focus tasks for {day === today ? 'today' : 'this day'}" action="Plan" tone="focus" class="py-2" onclick={plan} />
      {/if}
    {/if}
    {#if stakes}
      <p class="-mt-1 flex items-center gap-1.5 text-sm font-medium text-streak">
        <Flame class="size-3.5" strokeWidth={2.5} />{stakes === 1 ? '1 streak' : `${stakes} streaks`} at stake tonight
      </p>
    {/if}
  </section>
{/if}
