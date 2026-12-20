<script lang="ts">
import Flame from "@lucide/svelte/icons/flame";
import {
  atStake,
  kept,
  streak,
  type TrackedHabit,
} from "#lib/domain/habits.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { cn } from "#lib/ui/cn.ts";
import { pop } from "#lib/ui/pop.ts";
import CrackedFlame from "./CrackedFlame.svelte";

let {
  habit,
  day,
  class: className,
}: {
  habit: TrackedHabit;
  /** The streak through this day; it lights up once the day is kept. */
  day: string;
  class?: string;
} = $props();
let run = $derived(streak(habit, day));
let lit = $derived(kept(habit, day, clock.today));
// The evening of a day that would end the streak.
let late = $derived(clock.evening && atStake(habit, day, clock.today));
// Missed last time: one more miss ends it.
let cracked = $derived(run.fragile && !lit);
let unit = $derived(habit.weeklyGoal ? "week" : "day");
let label = $derived(
  `${run.count}-${unit} streak${run.fragile ? `, missed last ${unit}: don't miss twice` : ""}`,
);
</script>

<!-- The one streak mark: lit once the day is kept, outlined while
     it is open, cracked after a miss. -->
{#if run.count > 0}
  {#key run.count}
    <span role="img" aria-label={label} title={label} in:pop
      class={cn(
        "flex h-4.5 min-w-4.5 shrink-0 items-center justify-center gap-px rounded-full px-1 text-[0.6875rem] leading-none font-bold tabular-nums ring-2 ring-bg",
        lit
          ? "bg-streak text-bg"
          : cracked
            ? "bg-[color-mix(in_oklab,var(--color-streak)_16%,var(--color-bg))] text-streak shadow-[inset_0_0_0_1px_var(--color-streak)]"
            : late
              ? "bg-raised text-streak shadow-[inset_0_0_0_1px_var(--color-streak)]"
              : "bg-raised text-fg-muted shadow-[inset_0_0_0_1px_var(--color-border-strong)]",
        className,
      )}>
      {#if cracked}<CrackedFlame class="size-3" />{:else}<Flame class="size-2.5 {lit ? 'fill-current' : 'fill-current/20'}" strokeWidth={2.75} />{/if}{run.count}
    </span>
  {/key}
{/if}
