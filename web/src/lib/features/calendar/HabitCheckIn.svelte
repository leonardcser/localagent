<script lang="ts">
import {
  dayOffOn,
  maxHabitAmount,
  metGoal,
  progress,
  scheduled,
  slotDone,
  slotLabel,
  type TrackedHabit,
  tracking,
  withAmount,
} from "#lib/domain/habits.ts";
import RatingPicker from "#lib/features/habits/RatingPicker.svelte";
import { habits } from "#lib/stores/habits.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import Checkbox from "#lib/ui/Checkbox.svelte";
import Stepper from "#lib/ui/Stepper.svelte";

let { habit, day }: { habit: TrackedHabit; day: string } = $props();
let entry = $derived(progress(habit, day));
let kind = $derived(tracking(habit, entry));
let due = $derived(scheduled(habit, day));
let editable = $derived(due && day <= clock.today);
let status = $derived.by(() => {
  const off = dayOffOn(habit.daysOff, day);
  if (off) return off.note || "Day off";
  if (!due) return "Off schedule";
  if (!editable) return `Check in on ${day}`;
  if (kind === "rating") return `Rate ${day}`;
  return habit.negative ? "Uncheck for a slip" : `Check in for ${day}`;
});
</script>

<div class="flex items-center gap-3">
  {#if editable && kind === 'check'}
    <Checkbox checked={metGoal(entry)}
      label="{habit.negative ? 'Avoid' : 'Complete'} {habit.title}"
      onchange={() => habits.tap(habit, day)} />
  {/if}
  <div class="min-w-0">
    <p class="text-sm text-fg-muted">{habit.negative ? 'Avoid' : 'Habit'} · {status}</p>
    <p class="break-words font-medium">{habit.title}</p>
    {#if due && kind === 'times'}
      <div class="mt-1 flex flex-wrap gap-x-4 gap-y-1">
        {#each habit.slots as _, slot}
          <span class="flex min-h-ctl-md items-center gap-2 text-sm">
            {#if editable}
              <Checkbox checked={slotDone(habit, entry, slot)}
                label="Complete {habit.title} ({slotLabel(habit, slot)})"
                onchange={() => habits.tap(habit, day, slot)} />
            {/if}
            {slotLabel(habit, slot)}
          </span>
        {/each}
      </div>
    {:else if due && kind === 'rating'}
      <div class="mt-1"><RatingPicker {habit} {day} disabled={!editable} /></div>
    {:else if due && kind === 'count'}
      <div class="mt-1 flex items-center gap-2 text-sm text-fg-muted tabular-nums">
        {#if editable}
          <Stepper size="sm" label="{habit.title} amount" max={maxHabitAmount} step={habit.amountStep}
            bind:value={() => entry.amount, (n) => void habits.save(habit, day, withAmount(entry, n))} class="w-28" />
          <span class="[overflow-wrap:anywhere]">of {entry.goal} {habit.unit}</span>
        {:else}
          <span class="[overflow-wrap:anywhere]">{entry.amount} / {entry.goal} {habit.unit}</span>
        {/if}
      </div>
    {/if}
  </div>
</div>
