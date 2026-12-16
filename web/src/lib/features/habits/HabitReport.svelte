<script lang="ts">
import CalendarDays from "@lucide/svelte/icons/calendar-days";
import TreePalm from "@lucide/svelte/icons/tree-palm";
import { addDays, parseDay } from "#lib/domain/dates.ts";
import {
  cadence,
  dayLabel,
  dayOffOn,
  habitHistory,
  metGoal,
  share,
  slipped,
  slotRates,
  type TrackedHabit,
  weekdays,
} from "#lib/domain/habits.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { coverDays, eventsOn } from "./context.ts";
import Dialog from "#lib/ui/Dialog.svelte";
import IconBadge from "#lib/features/icons/IconBadge.svelte";
import HabitRing from "./HabitRing.svelte";
import StreakBadge from "./StreakBadge.svelte";
import { lookColor } from "#lib/features/icons/icons.ts";

let {
  habit,
  day,
  select,
  open = $bindable(),
}: {
  habit: TrackedHabit;
  day: string;
  /** Opens a day for review. Without it the days are read-only. */
  select?: (d: string) => void;
  open: boolean;
} = $props();
let dates = $derived(
  Array.from({ length: 28 }, (_, i) => addDays(day, i - 27)),
);
let row = $derived(habitHistory([habit], dates, 100).rows[0]);
let amounts = $derived(
  row?.days.flatMap((e) => (e?.amount ? [e.amount] : [])) ?? [],
);
let total = $derived(amounts.reduce((sum, n) => sum + n, 0));
let summary = $derived.by(() => {
  if (habit.rating)
    return amounts.length
      ? ` · ${(total / amounts.length).toFixed(1)} average`
      : "";
  if (habit.slots.length > 1)
    return ` · ${slotRates(habit, row?.days ?? [])
      .map((s) => `${s.label} ${s.percent}%`)
      .join(", ")}`;
  if (habit.amountGoal > 1) return ` · ${total} ${habit.unit || "units"} total`;
  return "";
});
const date = new Intl.DateTimeFormat("en-GB", {
  day: "numeric",
  month: "short",
});
const weekday = new Intl.DateTimeFormat("en-GB", {
  weekday: "short",
  day: "numeric",
  month: "short",
});
$effect(() => {
  void coverDays(dates[0], day);
});
/** Past days the habit was due but missed, newest first, with what else went on. */
let missed = $derived(
  habit.weeklyGoal || !row
    ? []
    : dates
        .flatMap((d, i) => {
          const entry = row.days[i];
          return entry && d < clock.today && !metGoal(entry)
            ? [{ day: d, events: eventsOn(d) }]
            : [];
        })
        .reverse(),
);
</script>

<Dialog bind:open title={habit.title} subtitle="{habit.negative ? 'Avoid' : 'Build'} · {cadence(habit)}">
  {#snippet leading()}<IconBadge look={habit} />{/snippet}
  {#snippet trailing()}<StreakBadge {habit} {day} />{/snippet}
  <div class="flex flex-col gap-4">
    {#if row}
      <p class="text-sm text-fg-muted tabular-nums">
        {date.format(parseDay(dates[0]))} - {date.format(parseDay(day))} ·
        <strong class="font-medium text-habit">{row.done}{habit.weeklyGoal ? '' : ` of ${row.due}`} {row.done === 1 && (habit.weeklyGoal || row.due === 1) ? 'day' : 'days'}</strong>
        {habit.negative ? 'avoided' : habit.rating ? 'good' : 'on target'}{summary}
      </p>
      <div class="grid grid-cols-7 gap-y-1 text-center text-xs tabular-nums">
        {#each dates.slice(0, 7) as d}<span class="pb-1 font-medium text-fg-subtle">{weekdays[(parseDay(d).getDay() + 6) % 7].slice(0, 1)}</span>{/each}
        {#each dates as d, i}
          {@const entry = row.days[i]}
          {@const off = dayOffOn(habit.daysOff, d)}
          <button type="button" disabled={!entry || !select} onclick={() => { open = false; select?.(d) }}
            aria-label="{d}: {entry ? dayLabel(habit, entry) : off ? `Day off${off.note ? `, ${off.note}` : ''}` : 'Not due'}"
            class="grid h-10 place-items-center rounded-md transition-colors duration-100 enabled:hover:bg-hover {entry ? '' : 'text-fg-subtle'}">
            <HabitRing value={entry ? share(habit, entry) : 0} slip={!!entry && slipped(habit, entry)} color={lookColor(habit)} class="size-8 {entry ? '' : '[--track:transparent]'} {off ? 'text-habit' : ''}">{#if off}<TreePalm class="size-3.5" />{:else}{Number(d.slice(-2))}{/if}</HabitRing>
          </button>
        {/each}
      </div>
      {#if missed.length}
        <section aria-label="Missed days">
          <h3 class="mb-1 text-sm font-semibold">Missed</h3>
          <ul class="space-y-0.5 text-sm">
            {#each missed.slice(0, 6) as m (m.day)}
              <li class="flex min-w-0 gap-2">
                <span class="w-24 shrink-0 text-fg-muted tabular-nums">{weekday.format(parseDay(m.day))}</span>
                {#if m.events.length}
                  <span class="flex min-w-0 items-center gap-1.5 text-fg-muted"><CalendarDays class="size-3.5 shrink-0" /><span class="truncate">{m.events.join(', ')}</span></span>
                {/if}
              </li>
            {/each}
          </ul>
        </section>
      {/if}
      {#if select}<p class="text-sm text-fg-muted">Choose a day to review or correct its check-ins.</p>{/if}
    {/if}
  </div>
</Dialog>
