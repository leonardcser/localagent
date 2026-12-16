<script lang="ts">
import CalendarDays from "@lucide/svelte/icons/calendar-days";
import Clock from "@lucide/svelte/icons/clock";
import MapPin from "@lucide/svelte/icons/map-pin";
import SquareCheck from "@lucide/svelte/icons/square-check";
import { onMount, tick } from "svelte";
import { clockTime, localDay } from "#lib/domain/dates.ts";
import { dueFields } from "#lib/domain/taskDates.ts";
import { calendars } from "#lib/stores/calendars.svelte.ts";
import { entries } from "#lib/stores/entries.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Input from "#lib/ui/Input.svelte";
import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
import { calendar, localZone } from "./calendar.svelte.ts";
import type { CalendarDraft, Mode } from "./draft.svelte.ts";
import EventOptions, { type EventOptionValues } from "./EventOptions.svelte";
import type { Owner } from "./items.ts";
import NotesField from "./NotesField.svelte";
import ScheduleFields from "./ScheduleFields.svelte";
import TaskPicker from "./TaskPicker.svelte";

let { draft }: { draft: CalendarDraft } = $props();
const modes = [
  { value: "event", label: "Event", icon: CalendarDays },
  { value: "task", label: "Task", icon: SquareCheck },
  { value: "block", label: "Block", icon: Clock },
] satisfies { value: Mode; label: string; icon: typeof Clock }[];
let input = $state<HTMLInputElement>();
let form: HTMLFormElement;
let owner = $state<Owner | "new" | null>(null);
let query = $state("");
let options = $state<Omit<EventOptionValues, "rrule" | "calendarId">>({
  busy: true,
  reminders: [],
});
let canCreate = $derived(
  draft.mode === "task"
    ? !!draft.title.trim() && !!draft.day && (draft.allDay || !!draft.from)
    : !!draft.span && (draft.mode === "event" ? !!draft.title.trim() : !!owner),
);

onMount(() => {
  draft.calendarId ||= calendars.defaultId;
  void tick().then(() => input?.focus());
});

function changeMode(mode: Mode) {
  if (mode === draft.mode) return;
  if (mode === "block" && query !== draft.title) owner = null;
  draft.switchMode(mode);
}

function choose(link: Owner | "new", title: string) {
  owner = link;
  query = title;
  draft.title = title;
  void tick().then(() =>
    form?.querySelector<HTMLButtonElement>('button[type="submit"]')?.focus(),
  );
}

function setOptions(patch: Partial<EventOptionValues>) {
  const { rrule, calendarId, ...rest } = patch;
  if (rrule !== undefined) draft.rrule = rrule;
  if (calendarId) draft.calendarId = calendarId;
  options = { ...options, ...rest };
}

function create() {
  if (!canCreate) return;
  const title = draft.title.trim();
  const notes = draft.notes.trim() || undefined;
  if (draft.mode === "task") {
    tasks.add({ title, ...dueFields(draft.due), notes });
    calendar.close();
    return;
  }
  const span = draft.span;
  if (!span) return;
  if (draft.mode === "event") {
    entries.add({
      ...span,
      ...options,
      title,
      notes,
      location: draft.location.trim() || undefined,
      rrule: draft.rrule ?? undefined,
      calendarId: draft.calendarId || undefined,
      tz: "startAt" in span ? localZone() : undefined,
    });
  } else if (owner === "new") {
    const end = "endAt" in span ? new Date(span.endAt) : new Date();
    const task = tasks.add({
      title,
      ...dueFields(`${localDay(end)}T${clockTime(end)}`),
    });
    entries.add({ ...span, notes, taskId: task.id });
  } else if (owner) entries.add({ ...span, notes, ...owner });
  calendar.close();
}

function onenter() {
  if (canCreate) create();
  else input?.focus();
}
</script>

<form bind:this={form} class="flex flex-col gap-4" onsubmit={(e) => { e.preventDefault(); create(); }}>
  {#if draft.mode !== "block"}
    <Input bind:value={draft.title} bind:ref={input} placeholder="Add a title…" aria-label="Title" autocomplete="off" required />
  {:else if owner}
    <div class="flex items-center gap-2 rounded-md bg-fill px-2.5 py-1">
      <div class="min-w-0 flex-1">
        <p class="truncate text-sm text-fg-muted">{owner === "new" ? "New task" : "habitId" in owner ? "Habit" : "Task"}</p>
        <p class="truncate font-medium">{draft.title}</p>
      </div>
      <Button variant="ghost" onclick={async () => { owner = null; await tick(); input?.select(); }}>Change</Button>
    </div>
  {:else}
    <TaskPicker creating bind:query={draft.title} bind:ref={input} onpick={choose} oncreate={(name) => choose("new", name)} />
  {/if}
  <SegmentedControl label="Entry type" {onenter} options={modes} bind:value={() => draft.mode, changeMode} class="order-first w-full" />
  <ScheduleFields schedule={draft} kind={draft.mode} />
  {#if draft.mode === "event"}
    <Input bind:value={draft.location} icon={MapPin} placeholder="Add location" aria-label="Location" autocomplete="off" />
  {/if}
  <NotesField bind:value={draft.notes} />
  {#if draft.mode === "event"}
    <EventOptions
      value={{ ...options, rrule: draft.rrule, calendarId: draft.calendarId }}
      timed={!draft.allDay}
      onchange={setOptions}
    />
  {/if}
  <Button type="submit" variant="primary" class="self-end touch:w-full" disabled={!canCreate}>
    {draft.mode === "block" && owner === "new" ? "Create task and block" : `Create ${draft.mode}`}
  </Button>
</form>
