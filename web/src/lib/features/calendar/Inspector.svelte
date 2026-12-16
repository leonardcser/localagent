<script lang="ts">
import ArrowUpRight from "@lucide/svelte/icons/arrow-up-right";
import MapPin from "@lucide/svelte/icons/map-pin";
import Trash2 from "@lucide/svelte/icons/trash-2";
import X from "@lucide/svelte/icons/x";
import { onMount } from "svelte";
import type { EntryPatch, Override } from "#lib/api/types.ts";
import { spanLabel } from "#lib/domain/calendar.ts";
import { localDay } from "#lib/domain/dates.ts";
import { projectHref } from "#lib/domain/projects.ts";
import { describeRecurrence } from "#lib/domain/recurrence.ts";
import { markColor } from "#lib/features/areas/areaColor.ts";
import { calendars } from "#lib/stores/calendars.svelte.ts";
import { entries } from "#lib/stores/entries.svelte.ts";
import { habits } from "#lib/stores/habits.svelte.ts";
import { projects } from "#lib/stores/projects.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Checkbox from "#lib/ui/Checkbox.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import Input from "#lib/ui/Input.svelte";
import Pane from "#lib/ui/Pane.svelte";
import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
import Toolbar from "#lib/ui/Toolbar.svelte";
import { calendarHue } from "./calendarColor.ts";
import {
  calendar,
  entrySpan,
  localZone,
  openTask,
  overrideOf,
  removeOccurrence,
  type Scope,
  type Selection,
  sameSpan,
  spanChange,
  spanOf,
} from "./calendar.svelte.ts";
import CreateEntry from "./CreateEntry.svelte";
import { Schedule } from "./draft.svelte.ts";
import EventOptions, { type EventOptionValues } from "./EventOptions.svelte";
import HabitCheckIn from "./HabitCheckIn.svelte";
import type { Owner } from "./items.ts";
import NotesField from "./NotesField.svelte";
import ScheduleFields from "./ScheduleFields.svelte";
import TaskPicker from "./TaskPicker.svelte";

let { selection }: { selection: Selection } = $props();

let draft = $derived(selection.kind === "draft" ? selection.draft : undefined);
let entry = $derived(
  selection.kind === "entry" ? entries.byId.get(selection.id) : undefined,
);
// The selected occurrence; after the entry starts or stops repeating, the
// first one left.
let occurrence = $derived.by(() => {
  if (!entry || selection.kind !== "entry") return undefined;
  const id = entry.id;
  const own = entries.occurrences
    .filter((o) => o.entryId === id)
    .toSorted((a, b) => a.start - b.start);
  return own.find((o) => o.recurrenceId === selection.recurrenceId) ?? own[0];
});
let source = $derived(entry && calendars.byId.get(entry.calendarId));
let editable = $derived(!!entry && calendars.editable(entry.calendarId));
let task = $derived(entry?.taskId ? tasks.byId.get(entry.taskId) : undefined);
let habit = $derived(habits.all.find((h) => h.id === entry?.habitId));
let project = $derived(
  entry?.projectId ? projects.byId.get(entry.projectId) : undefined,
);
let isEvent = $derived(!!entry?.title);
let heading = $derived(
  draft
    ? "New"
    : !editable
      ? (source?.name ?? "Event")
      : isEvent
        ? "Event"
        : "Time block",
);

let scope = $state<Scope>("this");
let rid = $derived(entry?.rrule ? occurrence?.recurrenceId : undefined);
/** Edits go to the selected occurrence only. */
let single = $derived(!!rid && scope === "this");

let title = $derived(single ? (occurrence?.title ?? "") : (entry?.title ?? ""));
let location = $derived(
  single ? (occurrence?.location ?? "") : (entry?.location ?? ""),
);
let notes = $derived(single ? (occurrence?.notes ?? "") : (entry?.notes ?? ""));
let current = $derived(
  entry && occurrence ? (single ? spanOf(occurrence) : entrySpan(entry)) : null,
);
let schedule = $derived(current && new Schedule(current));
let day = $derived(occurrence ? localDay(new Date(occurrence.start)) : "");
let changingOwner = $state(false);
let query = $state("");

/** Saves a change to the selected occurrence or the whole entry. */
function save(one: Omit<Override, "recurrenceId">, series: EntryPatch) {
  if (!entry) return;
  if (single && rid)
    void entries.setOccurrence(entry.id, rid, {
      ...overrideOf(entry, rid),
      ...one,
    });
  else void entries.update(entry.id, series);
}

function saveSpan() {
  const span = schedule?.span;
  if (!entry || !span || !current || sameSpan(span, current)) return;
  const zone = "startAt" in span && entry.rrule && !entry.tz;
  save(spanChange(span), zone ? { ...span, tz: localZone() } : span);
}

function saveText() {
  if (!entry || !occurrence || !editable) return;
  const next = {
    title: title.trim(),
    location: location.trim(),
    notes: notes.trim(),
  };
  const was = single ? occurrence : entry;
  const change = Object.fromEntries(
    Object.entries(next).filter(
      ([k, v]) =>
        v !== ((was[k as keyof typeof next] as string | undefined) ?? ""),
    ),
  );
  // An event keeps a title.
  if (isEvent && change.title === "") delete change.title;
  if (!Object.keys(change).length) return;
  save(change, change);
}

function saveOptions(patch: Partial<EventOptionValues>) {
  if (!entry) return;
  const zone = patch.rrule && entry.startAt !== undefined && !entry.tz;
  void entries.update(entry.id, zone ? { ...patch, tz: localZone() } : patch);
}

async function relink(owner: Owner) {
  if (!entry) return;
  changingOwner = false;
  await entries.update(entry.id, {
    taskId: null,
    habitId: null,
    projectId: null,
    ...owner,
  });
}

// Close the editor when its entry or occurrence disappears.
$effect(() => {
  if (selection.kind === "entry" && entries.loaded && !occurrence)
    calendar.close();
});

onMount(() => saveText);
</script>

<Pane>
  {#snippet header()}
    <h2 class="min-w-0 flex-1 truncate text-base font-semibold">{heading}</h2>
    <Toolbar label="{heading} actions">
      {#if entry && occurrence && editable}
        <IconButton
          icon={Trash2}
          label={isEvent ? "Delete event" : "Delete time block"}
          shortcut="backspace"
          onclick={() => entry && occurrence && removeOccurrence({ entry, occurrence })}
        />
      {/if}
      <IconButton icon={X} label="Close" shortcut="esc" onclick={() => calendar.close()} />
    </Toolbar>
  {/snippet}

  <div class="flex flex-col gap-4">
    {#if draft}
      <CreateEntry {draft} />
    {:else if entry && occurrence && !editable}
      <div class="flex flex-col gap-1">
        <p class="text-base font-medium break-words">{occurrence.title}</p>
        <p class="text-sm text-fg-muted">{spanLabel(occurrence)}</p>
        {#if entry.rrule}
          <p class="text-sm text-fg-muted">{describeRecurrence(entry.rrule)}</p>
        {/if}
      </div>
      {#if occurrence.location}
        <p class="flex items-start gap-2 text-sm break-words">
          <MapPin class="mt-0.5 size-icon shrink-0 text-fg-subtle" strokeWidth={1.75} />
          {occurrence.location}
        </p>
      {/if}
      {#if occurrence.notes}
        <p class="text-sm whitespace-pre-wrap break-words">{occurrence.notes}</p>
      {/if}
      <p class="flex items-center gap-2 border-t border-border pt-3 text-sm text-fg-subtle">
        <span class="size-2.5 shrink-0 rounded-full" style:background={markColor(calendarHue(source))}></span>
        <span class="min-w-0 truncate">{source?.name} · read-only</span>
        <a href="/settings/calendars" class="ml-auto shrink-0 text-accent hover:underline">Calendars</a>
      </p>
    {:else if entry && occurrence && schedule}
      {#if rid}
        <SegmentedControl
          size="sm"
          label="Change"
          options={[
            { value: "this", label: "This event" },
            { value: "all", label: "All events" },
          ]}
          bind:value={() => scope, (s) => { saveText(); scope = s; }}
          class="w-full"
        />
      {/if}
      {#if isEvent}
        <Input
          bind:value={title}
          aria-label="Event title"
          onblur={saveText}
          onkeydown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); }}
        />
      {:else if habit}
        {#key `${habit.id}:${day}`}
          <HabitCheckIn {habit} {day} />
        {/key}
      {:else if project}
        <p class="text-base font-medium break-words">{project.title}</p>
      {:else if task}
        <div class="flex items-start gap-2.5">
          <Checkbox
            checked={task.status === "done"}
            label="Complete {task.title}"
            class="mt-px touch:mt-0"
            onchange={() => task && (task.status === "done" ? tasks.update(task.id, { status: "todo" }) : tasks.complete(task.id))}
          />
          <p class="min-w-0 flex-1 text-base font-medium break-words {task.status === 'done' ? 'text-fg-subtle line-through' : ''}">
            {task.title}
          </p>
        </div>
      {/if}

      <ScheduleFields {schedule} kind={isEvent ? "event" : "block"} onchange={saveSpan} />
      {#if isEvent}
        <Input
          bind:value={location}
          icon={MapPin}
          placeholder="Add location"
          aria-label="Location"
          onblur={saveText}
          onkeydown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); }}
        />
      {/if}
      <NotesField bind:value={notes} onblur={saveText} />
      {#if isEvent && !single}
        <EventOptions
          value={entry}
          timed={entry.startAt !== undefined}
          onchange={saveOptions}
        />
      {/if}

      {#if !isEvent}
        {#if changingOwner}
          <TaskPicker bind:query onpick={relink} oncreate={(name) => relink({ taskId: tasks.add({ title: name }).id })} />
        {/if}
        <div class="flex flex-wrap gap-2">
          {#if habit}
            <Button icon={ArrowUpRight} href="/habits">Open habits</Button>
          {:else if project}
            <Button icon={ArrowUpRight} href={projectHref(project.id)}>Open project</Button>
          {:else if task}
            <Button icon={ArrowUpRight} onclick={() => task && openTask(task.id)}>Open task</Button>
          {/if}
          {#if !changingOwner}
            <Button variant="ghost" onclick={() => (changingOwner = true)}>Change what it's for</Button>
          {/if}
        </div>
      {/if}
    {/if}
  </div>
</Pane>
