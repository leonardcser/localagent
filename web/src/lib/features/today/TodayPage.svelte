<script lang="ts">
import CalendarCheck from "@lucide/svelte/icons/calendar-check";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import Maximize2 from "@lucide/svelte/icons/maximize-2";
import Minimize2 from "@lucide/svelte/icons/minimize-2";
import Plus from "@lucide/svelte/icons/plus";
import { onMount } from "svelte";
import { flip } from "svelte/animate";
import { atMinutes } from "#lib/domain/calendar.ts";
import { addDays, parseDay } from "#lib/domain/dates.ts";
import { focusDone, focusOn, maxFocus } from "#lib/domain/day.ts";
import { noRules } from "#lib/domain/ordering.ts";
import { flatten, scopeGroups } from "#lib/domain/taskQuery.ts";
import { dueFields } from "#lib/domain/taskDates.ts";
import HabitRow from "#lib/features/habits/HabitRow.svelte";
import {
  habitBlocks,
  routine,
  stackCard,
  upNext,
} from "#lib/features/habits/routine.ts";
import {
  focusMode,
  offerFocusMode,
} from "#lib/features/shell/focusMode.svelte.ts";
import { moveTo } from "#lib/features/tasks/actions.ts";
import AddButton from "#lib/features/tasks/AddButton.svelte";
import QuickAdd from "#lib/features/tasks/QuickAdd.svelte";
import TaskContextMenu from "#lib/features/tasks/TaskContextMenu.svelte";
import TaskGroups from "#lib/features/tasks/TaskGroups.svelte";
import { clock } from "#lib/stores/clock.svelte.ts";
import { entries } from "#lib/stores/entries.svelte.ts";
import { habits } from "#lib/stores/habits.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import List from "#lib/ui/List.svelte";
import ListSection from "#lib/ui/ListSection.svelte";
import Page from "#lib/ui/Page.svelte";
import { sortable } from "#lib/ui/sortable.ts";
import Tooltip from "#lib/ui/Tooltip.svelte";
import { dayStanding } from "./day.svelte.ts";
import DayProgress from "./DayProgress.svelte";
import DayStrip from "./DayStrip.svelte";
import FocusRow from "./FocusRow.svelte";
import NowCard from "./NowCard.svelte";
import PlanDay from "./PlanDay.svelte";

let day = $derived(clock.today);
let focus = $derived(focusOn(tasks.all, day));
let nextFocus = $derived(focus.find((t) => !focusDone(t, day)));
let rows = $derived(routine(habits.all, day));
let next = $derived(upNext(rows, day, 3));
let blocks = $derived(habitBlocks(day));
let focusIds = $derived(new Set(focus.map((t) => t.id)));
let rest = $derived(
  scopeGroups(
    tasks.all.filter((t) => !focusIds.has(t.id)),
    { list: "today" },
    day,
    { keep: tasks.lingering },
  ),
);
let restCount = $derived(flatten(rest).length);
let won = $derived(dayStanding.consistency);

/** Focus tasks go in any order; the first open one is up next. */
const focusOrder = sortable({
  place: (_id, _list, index) => index,
  drop: (id, _list, index) =>
    moveTo(
      focus.filter((t) => t.id !== id),
      id,
      index,
      noRules,
    ),
});

let planning = $state(false);
let more = $state(false);

onMount(() => {
  void habits.load();
  void entries.cover(atMinutes(day, 0), atMinutes(addDays(day, 1), 0));
  return offerFocusMode();
});
</script>

<svelte:head><title>Today · localagent</title></svelte:head>

<Page title="Today" subtitle={parseDay(day).toLocaleDateString(undefined, { weekday: 'long', day: 'numeric', month: 'long' })} class="px-gutter max-md:pb-24">
  {#snippet actions()}
    {#if won.days >= 7}
      <Tooltip label="Days won of the last 30 with something to win{won.previous.days ? ` · ${won.previous.won} the 30 before` : ''}">
        {#snippet trigger({ props })}
          <span {...props} class="mr-1 rounded-full bg-habit-fill/12 px-2.5 py-1 text-sm font-medium text-habit tabular-nums max-sm:hidden">{won.won} of {won.days} days won</span>
        {/snippet}
      </Tooltip>
    {/if}
    <IconButton icon={CalendarCheck} label="Plan the day" onclick={() => (planning = true)} />
    <IconButton icon={focusMode.on ? Minimize2 : Maximize2} label={focusMode.on ? 'Leave focus mode' : 'Focus mode'} shortcut="f" class="max-md:hidden" onclick={() => focusMode.toggle()} />
  {/snippet}

  <DayProgress {day} plan={() => (planning = true)} />

  <NowCard idle={!nextFocus && !next.length} upNext={nextFocus?.id} />

  {#if focus.length}
    <ListSection title="Focus" class="-mx-gutter">
      {#snippet actions()}
        {#if focus.length < maxFocus}<Button size="sm" variant="ghost" icon={Plus} onclick={() => (planning = true)}>Add</Button>{/if}
      {/snippet}
      <TaskContextMenu>
        <div {@attach focusOrder}>
          <List label="Focus" data-sort-list="focus">
            {#each focus as t (t.id)}
              <div role="listitem" data-sort-id={t.id} animate:flip={{ duration: 200 }}><FocusRow task={t} {day} next={t === nextFocus} /></div>
            {/each}
          </List>
        </div>
      </TaskContextMenu>
    </ListSection>
  {/if}

  {#if next.length}
    <ListSection title="Up next" class="-mx-gutter">
      {#snippet actions()}<Button size="sm" variant="ghost" href="/habits">All habits</Button>{/snippet}
      <List label="Up next">
        {#each next as r, i (r.id)}
          <div role="listitem" class={stackCard(next, i)}>
            <HabitRow habit={r.habit} slot={r.slot} {day} times={blocks.get(r.habit.id) ?? []} next={i === 0} />
          </div>
        {/each}
      </List>
    </ListSection>
  {/if}

  <DayStrip {day} />

  <section class="-mx-gutter flex flex-col gap-2">
    <button type="button" aria-expanded={more} onclick={() => (more = !more)}
      class="mx-gutter flex h-ctl-md items-center gap-2 border-b border-border text-left">
      <h2 class="text-base font-semibold">Also today</h2>
      {#if restCount}<span class="text-sm tabular-nums text-fg-subtle">{restCount}</span>{/if}
      <ChevronRight class="ml-auto size-4 text-fg-subtle transition-transform duration-150 {more ? 'rotate-90' : ''}" />
    </button>
    <div class="px-gutter"><QuickAdd defaults={dueFields(day)} placeholder="Capture a task for today" /></div>
    {#if more}
      {#if restCount}
        <TaskGroups groups={rest} label="Also today" />
      {:else}
        <p class="px-gutter text-sm text-fg-muted">Nothing else is due today.</p>
      {/if}
    {/if}
  </section>
</Page>

<AddButton />
{#if planning}<PlanDay bind:open={planning} />{/if}
