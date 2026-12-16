<script lang="ts">
import type { Habit } from "#lib/api/types.ts";
import { progress, ratingScale, withAmount } from "#lib/domain/habits.ts";
import { habits } from "#lib/stores/habits.svelte.ts";
import { lookColor } from "#lib/features/icons/icons.ts";

let {
  habit,
  day,
  disabled = false,
  onrate,
}: {
  habit: Habit;
  day: string;
  disabled?: boolean;
  /** Called with the new rating, 0 when cleared, before it is saved. */
  onrate?: (rating: number) => void;
} = $props();
let entry = $derived(progress(habit, day));
let good = $derived(entry.amount >= entry.goal);

// Choosing the current rating again clears it.
function rate(n: number) {
  const next = entry.amount === n ? 0 : n;
  onrate?.(next);
  void habits.save(habit, day, withAmount(entry, next));
}
</script>

<div role="radiogroup" aria-label="Rate {habit.title}" class="flex gap-1.5" style:--tint={lookColor(habit)}>
  {#each { length: ratingScale }, i}
    {@const n = i + 1}
    <button type="button" role="radio" aria-checked={entry.amount === n} aria-label="{n} of {ratingScale}{n === entry.goal ? ', good day' : ''}" {disabled}
      class="grid size-10 place-items-center rounded-full font-semibold tabular-nums transition-colors duration-100 disabled:opacity-50 {n <= entry.amount ? (good ? 'bg-(--tint) text-accent-fg' : 'bg-(--tint)/20') : 'bg-fill text-fg-muted enabled:hover:bg-fill-strong'}"
      onclick={() => rate(n)}>{n}</button>
  {/each}
</div>
