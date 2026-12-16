<script lang="ts">
import type { Habit } from "#lib/api/types.ts";
import { maxHabitAmount, progress, withAmount } from "#lib/domain/habits.ts";
import { habits } from "#lib/stores/habits.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Stepper from "#lib/ui/Stepper.svelte";

/** Sets a counted habit's amount for a day. Every change saves at once. */
let { habit, day }: { habit: Habit; day: string } = $props();

let entry = $derived(progress(habit, day));
let share = $derived(Math.min(100, (100 * entry.amount) / entry.goal));

function set(amount: number) {
  void habits.save(habit, day, withAmount(entry, amount));
}
</script>

<div class="flex flex-col gap-3">
  <Stepper
    label="{habit.title} amount"
    max={maxHabitAmount}
    step={habit.amountStep}
    bind:value={() => entry.amount, set}
    class="h-12 w-full text-xl font-semibold touch:h-13"
  />
  <div class="flex items-center gap-3">
    <div class="h-1.5 flex-1 overflow-hidden rounded-full bg-fill-strong">
      <div class="h-full rounded-full bg-habit-fill transition-[width] duration-200" style:width="{share}%"></div>
    </div>
    <span class="shrink-0 text-sm text-fg-muted tabular-nums [overflow-wrap:anywhere]">
      <span class="font-medium text-fg">{entry.amount}</span> / {entry.goal} {habit.unit}
    </span>
  </div>
  <div class="grid grid-cols-2 gap-2">
    <Button disabled={!entry.amount} onclick={() => set(0)}>Reset</Button>
    <Button disabled={entry.amount >= entry.goal} onclick={() => set(entry.goal)}>Fill to goal</Button>
  </div>
</div>
