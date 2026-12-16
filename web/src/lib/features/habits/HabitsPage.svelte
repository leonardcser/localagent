<script lang="ts">
import Plus from "@lucide/svelte/icons/plus";
import Settings from "@lucide/svelte/icons/settings";
import TreePalm from "@lucide/svelte/icons/tree-palm";
import Target from "@lucide/svelte/icons/target";
import { goto } from "$app/navigation";
import { onMount } from "svelte";
import { flip } from "svelte/animate";
import { crossfade } from "svelte/transition";
import { MediaQuery } from "svelte/reactivity";
import { addDays, localDay, parseDay } from "#lib/domain/dates.ts";
import { dayOffOn, scheduled, section, weekScore } from "#lib/domain/habits.ts";
import { noRules, reorder } from "#lib/domain/ordering.ts";
import { entries } from "#lib/stores/entries.svelte.ts";
import { habits } from "#lib/stores/habits.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import EmptyState from "#lib/ui/EmptyState.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import List from "#lib/ui/List.svelte";
import ListSection from "#lib/ui/ListSection.svelte";
import Page from "#lib/ui/Page.svelte";
import { sortable } from "#lib/ui/sortable.ts";
import DayOffEditor from "./DayOffEditor.svelte";
import HabitEditor from "./HabitEditor.svelte";
import HabitRow from "./HabitRow.svelte";
import DayHeader from "./DayHeader.svelte";
import DayProgress from "#lib/features/today/DayProgress.svelte";
import History from "./History.svelte";
import {
  finished as settled,
  habitBlocks,
  linked,
  type Row,
  routine,
  stackCard,
  stackOf,
} from "./routine.ts";
import MonthCalendar from "./MonthCalendar.svelte";
import WeekStrip from "./WeekStrip.svelte";

let selected = $state("");
let today = $derived(clock.today);
let day = $derived(selected || today);
const still = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
// A finished row shows its check a moment before it moves down to Done.
let settling = $state(new Set<string>());
function settle(id: string) {
  if (still()) return;
  settling = new Set(settling).add(id);
  setTimeout(() => {
    const next = new Set(settling);
    next.delete(id);
    settling = next;
  }, 320);
}
const [send, receive] = crossfade({ duration: () => (still() ? 0 : 270) });

let due = $derived(habits.all.filter((h) => scheduled(h, day)));
let rows = $derived(routine(habits.all, day));
/** Done or let go for the day, once its check has shown. */
const finished = (r: Row) => !settling.has(r.id) && settled(r, day);
let allDay = $derived(rows.filter((r) => section(r.habit, day) === "allDay"));
let daily = $derived(
  rows.filter((r) => section(r.habit, day) === "daily" && !finished(r)),
);
let flexibleRows = $derived(
  rows.filter((r) => section(r.habit, day) === "weekly" && !finished(r)),
);
let done = $derived(
  rows.filter((r) => section(r.habit, day) !== "allDay" && finished(r)),
);
let reservations = $derived(habitBlocks(day));
$effect(() => {
  void entries.cover(
    parseDay(addDays(day, -7)).getTime(),
    parseDay(addDays(day, 8)).getTime(),
  );
});
let fixed = $derived(due.filter((h) => !h.weeklyGoal));
let flexible = $derived(due.filter((h) => h.weeklyGoal));
// The routine's first open step: always the one to do now.
let next = $derived(day === today ? daily[0]?.id : undefined);
const groups = {
  allDay: () => allDay,
  daily: () => daily,
  weekly: () => flexibleRows,
};
type GroupKey = keyof typeof groups;

/** Where a dragged row may go: anywhere in its own group. */
function place(id: string, key: string, index: number): number | null {
  const list = groups[key as GroupKey]?.() ?? [];
  if (!list.some((r) => r.id === id)) return null;
  return Math.max(0, Math.min(list.length - 1, index));
}

function drop(id: string, key: string, index: number) {
  const list = groups[key as GroupKey]();
  const row = list.find((r) => r.id === id);
  if (!row) return;
  const others = list.filter((r) => r.id !== id);
  const rank = reorder(others, row, index, noRules, habits.ranks);
  const stack =
    key === "daily"
      ? landing(row, others[index - 1], others[index])
      : stackOf(row);
  if (rank) void habits.move(id, rank, stack);
}

/** The stack of a daily row dropped between `above` and `below`: the one
 * they share, else its own while it stays beside it. */
function landing(row: Row, above?: Row, below?: Row) {
  const around = stackOf(above);
  if (around && around === stackOf(below)) return around;
  const own = stackOf(row);
  return own === around || own === stackOf(below) ? own : undefined;
}

/** Stacking a daily row onto the one above it, or out of its card. */
function stacking(list: Row[], i: number) {
  const r = list[i];
  const { up, down } = linked(list, i);
  if (up || down) return { stacked: true, run: () => void habits.stack(r.id) };
  const above = list[i - 1];
  return above
    ? { stacked: false, run: () => void habits.stack(r.id, above.id) }
    : undefined;
}
let weekly = $derived(weekScore(flexible, day, today));
/** A day off for every habit covering the shown day. */
let dayOff = $derived(
  dayOffOn(
    habits.daysOff.filter((d) => !d.habitId),
    day,
  ),
);
let empty = $derived(habits.loaded && !habits.all.length);
let editorOpen = $state(false);
let dayOffOpen = $state(false);
// The month sits in a pane like a task's detail when there's room for both.
const wide = new MediaQuery("(min-width: 80rem)");
let pane = $derived(wide.current && habits.loaded && !empty);
let calendarOpen = $state(false);

function select(d: string) {
  selected = d === today ? "" : d;
}

function add() {
  selected = "";
  editorOpen = true;
}

onMount(() => {
  void habits.load();
  const resume = () => {
    if (document.visibilityState === "visible") habits.refresh();
  };
  document.addEventListener("visibilitychange", resume);
  return () => document.removeEventListener("visibilitychange", resume);
});
</script>

{#snippet group(key: GroupKey | 'done', title: string, list: Row[], subtitle = '')}
  {#if list.length}
    <ListSection {title} class="-mx-gutter">
      {#snippet actions()}<span class="text-sm text-fg-muted tabular-nums">{subtitle}</span>{/snippet}
      <List label={title} data-sort-list={key === 'done' ? undefined : key}>
        {#each list as r, i (r.id)}
          <div role="listitem" data-sort-id={key === 'done' ? undefined : r.id} class={key === 'daily' ? stackCard(list, i) : ''} in:receive={{ key: r.id }} out:send={{ key: r.id }} animate:flip={{ duration: () => (still() ? 0 : 270) }}>
            <HabitRow habit={r.habit} slot={r.slot} {day} times={reservations.get(r.habit.id) ?? []} next={r.id === next} settle={() => settle(r.id)} {select} stacking={key === 'daily' ? stacking(list, i) : undefined} />
          </div>
        {/each}
      </List>
    </ListSection>
  {/if}
{/snippet}

<div class="flex h-full">
  <div class="min-w-0 flex-1">
    <Page title="Habits" {empty} class="px-gutter">
      {#snippet actions()}
        <IconButton icon={Plus} label="New habit" onclick={add} />
        <IconButton icon={TreePalm} label="Take days off" onclick={() => (dayOffOpen = true)} />
        <IconButton icon={Settings} label="Habit settings" onclick={() => goto('/habits/settings')} />
      {/snippet}
      {#if habits.failed}
        <div class="flex items-center justify-between gap-3">
          <p class="text-fg-muted">{habits.loaded ? 'Showing the last synced habits.' : 'Could not load habits.'}</p>
          <Button onclick={() => habits.load()}>Retry</Button>
        </div>
      {/if}
      {#if !habits.loaded && !habits.failed}
        <p role="status" class="text-fg-muted">Loading habits…</p>
      {:else if empty}
        <EmptyState
          icon={Target}
          title="Start with one habit"
          description="Pick something to build or avoid. Check in on set days, or aim for a few days each week."
        >
          <Button icon={Plus} variant="primary" onclick={add}>Add your first habit</Button>
        </EmptyState>
      {:else if habits.loaded}
        <div class="flex flex-col gap-2">
          <DayHeader {day} {select} openCalendar={pane ? undefined : () => (calendarOpen = true)} />
          {#if !pane}<WeekStrip {day} {select} />{/if}
        </div>
        <DayProgress {day} />
        {#if dayOff}
          <EmptyState icon={TreePalm} title={dayOff.note || 'Day off'} description="Nothing counts on a day off and streaks are kept.">
            {#if dayOff.endOn}<p class="mb-3 text-sm text-fg-muted">Habits are back on {parseDay(dayOff.endOn).toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'long' })}</p>{/if}
            <Button href="/habits/settings">Manage days off</Button>
          </EmptyState>
        {:else if !due.length}
          <EmptyState icon={Target} title="Nothing scheduled" description="No habits are due on this day." />
        {:else}
          <div class="contents" {@attach sortable({ place, drop })}>
            {@render group('allDay', 'All day', allDay)}
            {@render group('daily', 'Daily', daily)}
            {@render group('weekly', 'Weekly', flexibleRows, `${weekly.wins}/${flexible.length} met`)}
            {@render group('done', 'Done', done)}
          </div>
        {/if}
      {/if}
    </Page>
  </div>
  {#if pane}
    <aside aria-label="Month" class="w-90 shrink-0 border-l border-border">
      <MonthCalendar {day} {select} />
    </aside>
  {/if}
</div>

{#if calendarOpen && !pane}<History bind:open={calendarOpen} {day} {select} />{/if}
{#if editorOpen}<HabitEditor bind:open={editorOpen} />{/if}
{#if dayOffOpen}<DayOffEditor bind:open={dayOffOpen} start={day} />{/if}
