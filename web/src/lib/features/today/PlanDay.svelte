<script lang="ts">
import CalendarPlus from "@lucide/svelte/icons/calendar-plus";
import Clock from "@lucide/svelte/icons/clock";
import Trophy from "@lucide/svelte/icons/trophy";
import type { Task } from "#lib/api/types.ts";
import { atMinutes, nextFree } from "#lib/domain/calendar.ts";
import { addDays, clockTime, durationLabel } from "#lib/domain/dates.ts";
import { focusOn, leftOver } from "#lib/domain/day.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { entries } from "#lib/stores/entries.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Dialog from "#lib/ui/Dialog.svelte";
import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
import { toasts } from "#lib/ui/toast.svelte.ts";
import { dayStatus } from "./day.svelte.ts";
import FocusPicker from "./FocusPicker.svelte";

let { open = $bindable() }: { open: boolean } = $props();

// In the evening, with today settled, planning looks at tomorrow.
let which = $state<"today" | "tomorrow">(
  clock.evening &&
    dayStatus(clock.today).focus.reached &&
    focusOn(tasks.all, clock.today).length
    ? "tomorrow"
    : "today",
);
let day = $derived(which === "today" ? clock.today : addDays(clock.today, 1));
let before = $derived(addDays(day, -1));
let past = $derived(dayStatus(before));
let left = $derived(leftOver(tasks.all, day));
let focus = $derived(focusOn(tasks.all, day));

let from = $derived(atMinutes(day, 0));
let to = $derived(atMinutes(addDays(day, 1), 0));
let timed = $derived(
  entries.occurrences.filter((o) => !o.startOn && o.end > from && o.start < to),
);
/** The task's blocks on the day. */
const blocksOf = (t: Task) =>
  timed.filter((o) => entries.byId.get(o.entryId)?.taskId === t.id);

/** Reserves the task's estimate, or an hour, in the day's next free slot. */
function block(t: Task) {
  const minutes = t.estimateMinutes ?? 60;
  const start = nextFree(
    timed,
    day === clock.today ? Date.now() : atMinutes(day, 9 * 60),
    minutes,
    atMinutes(day, 22 * 60),
  );
  if (start === null) {
    toasts.show(`No free ${durationLabel(minutes)} left on this day`);
    return;
  }
  entries.add({
    taskId: t.id,
    startAt: start,
    endAt: start + minutes * 60_000,
  });
}

const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;
let leftNote = $derived.by(() => {
  if (!left.length) return "";
  const it = left.length === 1 ? "it" : "them";
  return `${plural(left.length, "focus task")} still open: carry ${it} over or let ${it} go.`;
});
let summary = $derived.by(() => {
  const parts = [];
  if (past.habits.total)
    parts.push(`${past.habits.done} of ${past.habits.total} habits`);
  if (past.focus.total)
    parts.push(`${past.focus.done} of ${past.focus.total} focus tasks`);
  return parts.join(" · ");
});

$effect(() => {
  void entries.cover(from, to);
});
</script>

<Dialog bind:open title="Plan the day" size="md">
  {#snippet trailing()}
    <SegmentedControl label="Day to plan" size="sm" bind:value={which} options={[{ value: 'today', label: 'Today' }, { value: 'tomorrow', label: 'Tomorrow' }]} />
  {/snippet}
  <div class="flex flex-col gap-5">
    <section aria-label={which === 'today' ? 'Yesterday' : 'Today'} class="flex items-center gap-3 rounded-lg bg-fill/60 px-3 py-2.5">
      {#if past.won}<Trophy class="size-5 shrink-0 text-habit" />{/if}
      <p class="text-sm">
        <strong class="font-semibold">{which === 'today' ? 'Yesterday' : 'Today'}{past.won ? ' was won' : ''}.</strong>
        <span class="text-fg-muted">{[summary || 'Nothing was planned.', leftNote].filter(Boolean).join('. ')}</span>
      </p>
    </section>

    <section class="flex flex-col gap-2">
      <h3 class="flex items-baseline justify-between gap-2 font-semibold">Pick your focus <span class="text-sm font-normal text-fg-muted">{tasks.focusTarget} of them win the day</span></h3>
      <FocusPicker {day} />
    </section>

    {#if focus.length}
      <section class="flex flex-col gap-1">
        <h3 class="font-semibold">Make time</h3>
        <ul class="flex flex-col gap-px">
          {#each focus as t (t.id)}
            {@const blocks = blocksOf(t)}
            <li class="flex min-h-row items-center gap-3 px-2">
              <span class="min-w-0 flex-1 truncate">{t.title}</span>
              {#if blocks.length}
                <span class="flex items-center gap-1 text-sm text-accent tabular-nums"><Clock class="size-3.5" />{clockTime(new Date(blocks[0].start))} - {clockTime(new Date(blocks[0].end))}{blocks.length > 1 ? ` +${blocks.length - 1}` : ''}</span>
              {:else if t.status !== 'done'}
                <Button size="sm" icon={CalendarPlus} onclick={() => block(t)}>Block {durationLabel(t.estimateMinutes ?? 60)}</Button>
              {/if}
            </li>
          {/each}
        </ul>
      </section>
    {/if}
  </div>
  {#snippet footer()}
    <Button variant="primary" onclick={() => (open = false)}>Done</Button>
  {/snippet}
</Dialog>
