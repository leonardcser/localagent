<script lang="ts">
import ListSection from "#lib/ui/ListSection.svelte";
import List from "#lib/ui/List.svelte";
import ListRow from "#lib/ui/ListRow.svelte";
import IconBadge from "#lib/features/icons/IconBadge.svelte";
import ArrowLeft from "@lucide/svelte/icons/arrow-left";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import CirclePlay from "@lucide/svelte/icons/circle-play";
import Plus from "@lucide/svelte/icons/plus";
import TreePalm from "@lucide/svelte/icons/tree-palm";

import { onMount } from "svelte";
import { setEvening } from "#lib/api/habits.ts";
import type { DayOff, Evening, Habit } from "#lib/api/types.ts";
import {
  cadence,
  dayOffOn,
  goalLabel,
  type TrackedHabit,
} from "#lib/domain/habits.ts";
import DayOffEditor from "#lib/features/habits/DayOffEditor.svelte";
import {
  dayOffRange,
  dayOffScope,
  resume,
  upcoming,
} from "#lib/features/habits/daysOff.ts";
import HabitEditor from "#lib/features/habits/HabitEditor.svelte";
import TargetEditor from "#lib/features/habits/TargetEditor.svelte";
import { habits } from "#lib/stores/habits.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import Page from "#lib/ui/Page.svelte";
import Select from "#lib/ui/Select.svelte";
import { formatMinutes } from "#lib/domain/calendar.ts";
import { reportError } from "#lib/api/client.ts";

const preference =
  "flex min-h-11 w-full items-center gap-2 rounded-md px-2 py-2 text-left transition-colors duration-100 hover:bg-hover";
let today = $derived(clock.today);
let daysOff = $derived(upcoming(habits.daysOff, today));
let active = $derived(habits.all.filter((h) => !h.endOn));
let archived = $derived(habits.all.filter((h) => h.endOn));
let targetOpen = $state(false);
let editorOpen = $state(false);
let selected = $state<Habit>();
let dayOffOpen = $state(false);
let dayOffHabit = $state<string>();
let editingDayOff = $state<DayOff>();
function edit(h?: Habit) {
  selected = h;
  editorOpen = true;
}
/** Opens the day off editor: a new day off (for a habit, or all) or an existing one. */
function openDayOff(habitId?: string, d?: DayOff) {
  dayOffHabit = habitId;
  editingDayOff = d;
  dayOffOpen = true;
}
/** The day off a habit is on today, if any. */
const offToday = (h: TrackedHabit) => dayOffOn(h.daysOff, today);
/** Default times when a nudge is turned on. */
const nudgeDefaults: Evening = { atStake: "20:00", review: "21:30" };
function nudge(key: keyof Evening, at: string) {
  if (at === habits.evening[key]) return;
  void habits.change(() => setEvening({ ...habits.evening, [key]: at }));
}
/** Times the day can end, on the hour from midnight to 06:00. */
const dayEnds = Array.from({ length: 7 }, (_, h) => `0${h}:00`);
let dayEnd = $derived(formatMinutes(clock.dayEnd));
async function changeDayEnd(at: string) {
  try {
    await clock.setDayEnd(at);
  } catch (err) {
    reportError(err, "Couldn't change when the day ends");
  }
}
onMount(() => {
  void habits.load();
});
</script>

<svelte:head><title>Habit settings · localagent</title></svelte:head>

{#snippet toggle(on:boolean)}
  <span class="flex h-5 w-9 shrink-0 items-center rounded-full p-0.5 transition-colors touch:h-6 touch:w-11 {on ? 'bg-accent' : 'bg-fg-subtle/60'}">
    <span class="size-4 rounded-full bg-white shadow-sm transition-transform touch:size-5 {on ? 'translate-x-4 touch:translate-x-5' : ''}"></span>
  </span>
{/snippet}

{#snippet nudgeRow(key: keyof Evening, label: string, hint: string)}
  {@const at = habits.evening[key]}
  <div class="{preference} hover:bg-transparent">
    <span class="min-w-0 flex-1">{label}<span class="block text-sm text-fg-muted">{hint}</span></span>
    {#if at}
      <input type="time" step="900" aria-label="{label} time" value={at} required
        class="h-ctl-sm w-28 shrink-0 rounded-md bg-fill px-2 text-base tabular-nums touch:h-ctl-md"
        onchange={(e) => e.currentTarget.value && nudge(key, e.currentTarget.value)} />
    {/if}
    <button role="switch" aria-checked={!!at} aria-label={label} onclick={() => nudge(key, at ? "" : nudgeDefaults[key])}>
      {@render toggle(!!at)}
    </button>
  </div>
{/snippet}

{#snippet list(title:string, items: TrackedHabit[])}
  {#if items.length}
    <ListSection {title} count={items.length}>
      <List label={title}>
        {#each items as h (h.id)}
          {@const off = offToday(h)}
          <ListRow onclick={() => edit(h)} class="py-2 transition-colors duration-100">
            {#snippet leading()}<IconBadge look={h} />{/snippet}
            <span class="sr-only">Edit </span>{h.title}
            {#snippet meta()}
              <span class="truncate text-fg-muted">
                {goalLabel(h)} · {off ? `Day off · ${dayOffRange(off)}` : cadence(h)}
              </span>
            {/snippet}
            {#snippet trailing()}
              {#if !h.endOn}
                <IconButton icon={TreePalm} label="Take days off from {h.title}" onclick={() => openDayOff(h.id)} />
              {/if}
            {/snippet}
          </ListRow>
        {/each}
      </List>
    </ListSection>
  {/if}
{/snippet}

<Page title="Habit settings">
  {#snippet leading()}
    <a href="/habits" aria-label="Back to habits" class="-ml-2 flex size-10 items-center justify-center rounded-lg hover:bg-hover"><ArrowLeft class="size-5" /></a>
  {/snippet}
  {#snippet actions()}
    <Button icon={Plus} variant="primary" aria-label="New habit" onclick={() => edit()}><span class="max-sm:hidden">New habit</span></Button>
  {/snippet}
  {#if habits.failed}<Button onclick={() => habits.load()}>Retry loading habits</Button>{/if}
  {#if habits.loaded}
    <ListSection title="Preferences">
      <div class="mx-[calc(var(--spacing-gutter)-0.5rem)]">
        <button class={preference} onclick={() => (targetOpen = true)}>
          <span class="flex-1">Daily targets</span>
          <span class="text-fg-muted tabular-nums">{habits.target}% of habits · {tasks.focusTarget} focus</span><ChevronRight class="size-icon text-fg-subtle" />
        </button>
        <div class="{preference} hover:bg-transparent">
          <label for="day-end" class="min-w-0 flex-1">Day ends at<span class="block text-sm text-fg-muted">Until then, late-night check-ins and done tasks count for the day before</span></label>
          <Select id="day-end" size="sm" class="w-32 shrink-0" bind:value={() => dayEnd, (v) => void changeDayEnd(v)}>
            {#each dayEnds as at (at)}<option value={at}>{at === '00:00' ? 'Midnight' : at}</option>{/each}
          </Select>
        </div>
      </div>
    </ListSection>
    <ListSection title="Evening">
      <div class="mx-[calc(var(--spacing-gutter)-0.5rem)]">
        {@render nudgeRow('atStake', 'Streaks at stake', 'A nudge while streaks or today\'s tasks are open')}
        {@render nudgeRow('review', 'Day review', "Rate the day and pick tomorrow's 3")}
      </div>
    </ListSection>
    <ListSection title="Days off" count={daysOff.length || undefined}>
      {#snippet actions()}
        <Button icon={TreePalm} size="sm" onclick={() => openDayOff()}>Take days off</Button>
      {/snippet}
      {#if daysOff.length}
        <List label="Days off">
          {#each daysOff as d (d.id)}
            {@const current = d.startOn <= today}
            <ListRow onclick={() => openDayOff(d.habitId, d)} class="py-2 transition-colors duration-100">
              {#snippet leading()}<TreePalm class="size-icon text-fg-muted" />{/snippet}
              <span class="sr-only">Edit </span>{d.note || 'Day off'}
              {#snippet meta()}
                <span class="truncate text-fg-muted">{dayOffScope(d)} · {dayOffRange(d)}</span>
              {/snippet}
              {#snippet trailing()}
                {#if current}
                  <Button icon={CirclePlay} aria-label="Resume {dayOffScope(d)}" onclick={() => resume(d, today)}>Resume</Button>
                {/if}
              {/snippet}
            </ListRow>
          {/each}
        </List>
      {:else}
        <p class="px-gutter text-sm text-fg-muted">Take days off for a trip, a hackathon or a sick day. Nothing counts and streaks are kept.</p>
      {/if}
    </ListSection>
    {@render list('Active',active)}
    {@render list('Archived',archived)}
    {#if !habits.all.length}<Button icon={Plus} onclick={() => edit()}>Add your first habit</Button>{/if}
  {/if}
</Page>

{#if editorOpen}<HabitEditor bind:open={editorOpen} habit={selected} />{/if}
{#if dayOffOpen}<DayOffEditor bind:open={dayOffOpen} habitId={dayOffHabit} dayOff={editingDayOff} />{/if}
{#if targetOpen}<TargetEditor bind:open={targetOpen} />{/if}
