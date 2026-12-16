<script lang="ts">
import Flame from "@lucide/svelte/icons/flame";
import Sparkles from "@lucide/svelte/icons/sparkles";
import Trophy from "@lucide/svelte/icons/trophy";
import { atStake, progress, scheduled, weekScore } from "#lib/domain/habits.ts";
import { habits } from "#lib/stores/habits.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import EmptyPrompt from "#lib/ui/EmptyPrompt.svelte";
import { pop } from "#lib/ui/pop.ts";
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
let won = $derived(useWeek ? weekly.percent === 100 : status.won);
let perfect = $derived(
  useWeek ||
    ((!score.total || score.done === score.total) &&
      focus.done === focus.total),
);
const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;
let toWin = $derived(
  [
    score.remaining ? plural(score.remaining, "habit") : "",
    focus.remaining ? plural(focus.remaining, "focus task") : "",
  ]
    .filter(Boolean)
    .join(" + "),
);
// Open habits whose streak ends tonight unless checked in.
let stakes = $derived(fixed.filter((h) => atStake(h, day, today)).length);
let partial = $derived(
  fixed
    .map((h) => progress(h, day))
    .filter((e) => e.amount > 0 && e.amount < e.goal)
    .map((e) => e.amount / e.goal)
    .sort((a, b) => b - a),
);
let any = $derived(score.total || focus.total || weekly.total);
</script>

{#if any || plan}
  <section aria-label="Progress" class="flex flex-col gap-3">
    <div class="flex items-center justify-between gap-2" role="status">
      <div class="flex items-center gap-2 font-semibold {won ? 'text-habit' : ''}">
        {#if won}
          {#key perfect}
            <span class="text-block" in:pop={{ duration: 480 }}>{#if perfect}<Sparkles class="size-5" />{:else}<Trophy class="size-5" />{/if}</span>
          {/key}
          {useWeek ? 'Weekly win!' : perfect ? 'Perfect day!' : 'Day won!'}
        {:else if useWeek}Weekly progress
        {:else if day !== today || !toWin}Daily progress
        {:else}{toWin} to win{/if}
      </div>
    </div>
    {#if useWeek}
      <ProgressBar label="Weekly goals" done={weekly.done} total={weekly.total} required={weekly.total} />
    {:else}
      {#if score.total}
        <div class="flex flex-col gap-1.5">
          <div class="flex items-baseline justify-between text-sm"><span class="text-fg-muted">Habits</span><span class="tabular-nums text-fg-muted"><strong class="font-semibold text-fg">{score.done}</strong> of {score.total}</span></div>
          <ProgressBar label="Habits" done={score.done} total={score.total} required={score.required} {partial} />
        </div>
      {/if}
      {#if focus.total}
        <div class="flex flex-col gap-1.5">
          <div class="flex items-baseline justify-between text-sm"><span class="text-fg-muted">Focus</span><span class="tabular-nums text-fg-muted"><strong class="font-semibold text-fg">{focus.done}</strong> of {focus.total}</span></div>
          <ProgressBar label="Focus tasks" tone="focus" done={focus.done} total={focus.total} required={focus.needed} />
        </div>
      {:else if plan && day >= today}
        <EmptyPrompt label="Pick up to 3 focus tasks for {day === today ? 'today' : 'this day'}" action="Plan" tone="focus" class="py-2" onclick={plan} />
      {/if}
    {/if}
    {#if stakes}
      <p class="-mt-1 flex items-center gap-1.5 text-sm {clock.evening ? 'font-medium text-streak' : 'text-fg-muted'}">
        <Flame class="size-3.5" strokeWidth={2.5} />{stakes === 1 ? '1 streak' : `${stakes} streaks`} at stake today
      </p>
    {/if}
  </section>
{/if}
