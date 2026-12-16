<script lang="ts">
import ChevronLeft from "@lucide/svelte/icons/chevron-left";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import TreePalm from "@lucide/svelte/icons/tree-palm";
import CalendarDays from "@lucide/svelte/icons/calendar-days";
import X from "@lucide/svelte/icons/x";
import { monthGrid, periodTitle } from "#lib/domain/calendar.ts";
import { addMonths, parseDay } from "#lib/domain/dates.ts";
import {
  habitHistory,
  type TrackedHabit,
  weekdays,
} from "#lib/domain/habits.ts";
import { habits } from "#lib/stores/habits.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import IconButton from "#lib/ui/IconButton.svelte";
import Pane from "#lib/ui/Pane.svelte";
import Toolbar from "#lib/ui/Toolbar.svelte";
import { allOffOn, coverDays, eventsOn } from "./context.ts";
import DayRing from "./DayRing.svelte";
import HabitReport from "./HabitReport.svelte";
import StreakBadge from "./StreakBadge.svelte";
import { lookColor, lookIcon } from "#lib/features/icons/icons.ts";

let {
  day,
  select,
  close,
}: {
  day: string;
  select: (day: string) => void;
  /** Shown as a close button when the calendar is in a sheet. */
  close?: () => void;
} = $props();
// Follows the selected day, until the month is paged on its own.
let month = $derived(day);
let days = $derived(monthGrid(month, 1).flat());
let dates = $derived(
  days.filter((d) => d.startsWith(month.slice(0, 7)) && d <= clock.today),
);
let history = $derived(habitHistory(habits.all, dates, habits.target));
let byDate = $derived(new Map(dates.map((d, i) => [d, history.scores[i]])));
let through = $derived(dates.at(-1) ?? day);
let report = $state<TrackedHabit>();
$effect(() => {
  void coverDays(days[0], days[days.length - 1]);
});
/** The selected day's context: a day off and the calendar's events. */
let dayOff = $derived(allOffOn(day));
let events = $derived(eventsOn(day));
</script>

<Pane>
  {#snippet header()}
    <h2 class="min-w-0 flex-1 truncate font-semibold">{periodTitle('month', month, 1)}</h2>
    <Toolbar label="Month">
      <IconButton icon={ChevronLeft} label="Previous month" onclick={() => (month = addMonths(month, -1))} />
      <IconButton icon={ChevronRight} label="Next month" disabled={month.slice(0, 7) >= clock.today.slice(0, 7)} onclick={() => (month = addMonths(month, 1))} />
      {#if close}<IconButton icon={X} label="Close" onclick={close} />{/if}
    </Toolbar>
  {/snippet}

  <p class="text-sm text-fg-muted tabular-nums">
    {#if history.tracked}<strong class="font-medium text-habit">{history.wins} of {history.tracked}</strong> days on target · {history.perfect} perfect
    {:else}No daily habits tracked{/if}
  </p>

  <div class="mt-3 grid grid-cols-7 gap-y-1 text-center">
    {#each weekdays as label}<span class="pb-1 text-xs font-medium text-fg-subtle">{label.slice(0, 1)}</span>{/each}
    {#each days as d (d)}
      {#if d.startsWith(month.slice(0, 7))}
        <DayRing day={d} class="h-11" badge selected={d === day} onclick={() => select(d)}
          score={byDate.get(d)} off={!!allOffOn(d)} />
      {:else}<span></span>{/if}
    {/each}
  </div>

  {#if dayOff || events.length}
    <div class="mt-3 space-y-1 text-sm text-fg-muted" aria-label="On {day}">
      <h3 class="font-medium text-fg">{parseDay(day).toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'long' })}</h3>
      {#if dayOff}<p class="flex items-center gap-1.5"><TreePalm class="size-3.5 shrink-0" />{dayOff.note || 'Day off'}</p>{/if}
      {#each events as title, i (i)}<p class="flex items-center gap-1.5"><CalendarDays class="size-3.5 shrink-0" /><span class="truncate">{title}</span></p>{/each}
    </div>
  {/if}

  {#if history.rows.length}
    <h3 class="mt-5 mb-1 border-t border-border pt-4 text-sm font-semibold">Habits this month</h3>
    <ul class="-mx-2">
      {#each history.rows as { h, done, due } (h.id)}
        {@const Icon = lookIcon(h.icon)}
        <li>
          <button type="button" class="flex min-h-ctl-lg w-full items-center gap-2.5 rounded-md px-2 text-left transition-colors duration-100 hover:bg-hover" onclick={() => (report = h)}>
            <Icon class="size-4 shrink-0" color={lookColor(h)} />
            <span class="min-w-0 flex-1 truncate">{h.title}</span>
            <StreakBadge habit={h} day={through} />
            <span class="shrink-0 text-right text-sm text-fg-muted tabular-nums">{done}{h.weeklyGoal ? (done === 1 ? ' day' : ' days') : `/${due}`}</span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</Pane>

{#if report}<HabitReport habit={report} {day} {select} bind:open={() => !!report, (open) => { if (!open) report = undefined }} />{/if}
