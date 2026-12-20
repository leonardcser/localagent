<script lang="ts">
import ProjectMark from "#lib/features/projects/ProjectMark.svelte";
import Ban from "@lucide/svelte/icons/ban";
import Bell from "@lucide/svelte/icons/bell";
import CalendarIcon from "@lucide/svelte/icons/calendar";
import ChartNoAxesColumn from "@lucide/svelte/icons/chart-no-axes-column";
import CircleDot from "@lucide/svelte/icons/circle-dot";
import Clock from "@lucide/svelte/icons/clock";
import CornerLeftUp from "@lucide/svelte/icons/corner-left-up";
import Ellipsis from "@lucide/svelte/icons/ellipsis";
import CalendarX from "@lucide/svelte/icons/calendar-x";
import ExternalLink from "@lucide/svelte/icons/external-link";
import Flag from "@lucide/svelte/icons/flag";
import Focus from "@lucide/svelte/icons/focus";
import GoalIcon from "@lucide/svelte/icons/goal";
import Hourglass from "@lucide/svelte/icons/hourglass";
import Link from "@lucide/svelte/icons/link";
import Play from "@lucide/svelte/icons/play";
import Square from "@lucide/svelte/icons/square";
import Repeat from "@lucide/svelte/icons/repeat";
import Timer from "@lucide/svelte/icons/timer";
import TagIcon from "@lucide/svelte/icons/tag";
import X from "@lucide/svelte/icons/x";
import FolderKanban from "@lucide/svelte/icons/folder-kanban";
import { type Snippet, tick } from "svelte";
import type { RepeatFrom, Task, TaskPatch } from "#lib/api/types.ts";
import {
  dueDay,
  dueLabel,
  dueState,
  dueTime,
  duration,
  durationLabel,
  parseDay,
  withDay,
} from "#lib/domain/dates.ts";
import { linkHost } from "#lib/domain/quickAdd.ts";
import { describeRecurrence } from "#lib/domain/recurrence.ts";
import { describeReminders } from "#lib/domain/reminders.ts";
import {
  deadlineOf,
  dueFields,
  dueOf,
  fromLocal,
  localStamp,
} from "#lib/domain/taskDates.ts";
import {
  priorities,
  priorityKeys,
  priorityLabels,
  priorityTone,
  SLIP_LIMIT,
  slippedDays,
} from "#lib/domain/priority.ts";
import { goalOf } from "#lib/domain/goals.ts";
import { addBlockFor } from "#lib/features/calendar/calendar.svelte.ts";
import { mentioned } from "#lib/domain/mentions.ts";
import { projectOf } from "#lib/domain/projects.ts";
import MentionedIn from "#lib/features/mentions/MentionedIn.svelte";
import MentionField from "#lib/features/mentions/MentionField.svelte";
import MentionText from "#lib/features/mentions/MentionText.svelte";
import { lookIcon } from "#lib/features/icons/icons.ts";
import { projects } from "#lib/stores/projects.svelte.ts";
import { sessionUi } from "#lib/features/sessions/sessionUi.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { entries } from "#lib/stores/entries.svelte.ts";
import { goals } from "#lib/stores/goals.svelte.ts";
import { sessions } from "#lib/stores/sessions.svelte.ts";
import { tags } from "#lib/stores/tags.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Checkbox from "#lib/ui/Checkbox.svelte";
import { cn } from "#lib/ui/cn.ts";
import IconButton from "#lib/ui/IconButton.svelte";
import Input from "#lib/ui/Input.svelte";
import Menu from "#lib/ui/Menu.svelte";
import MenuCheckItem from "#lib/ui/MenuCheckItem.svelte";
import OptionItem from "#lib/ui/OptionItem.svelte";
import Pane from "#lib/ui/Pane.svelte";
import Popover from "#lib/ui/Popover.svelte";
import ProgressSlider from "#lib/ui/ProgressSlider.svelte";
import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
import Tag from "#lib/ui/Tag.svelte";
import Textarea from "#lib/ui/Textarea.svelte";
import Toolbar from "#lib/ui/Toolbar.svelte";
import type { IconComponent } from "#lib/ui/types.ts";
import {
  cancel,
  setDeadline,
  setDeadlineEvent,
  setDue,
  setPriority,
  setStatus,
  setTime,
  statusLabels,
  toggleDone,
  toggleTag,
} from "./actions.ts";
import DatePicker from "./DatePicker.svelte";
import RecurrencePicker from "./RecurrencePicker.svelte";
import ReminderPicker from "./ReminderPicker.svelte";
import Subtasks from "./Subtasks.svelte";
import TagPicker from "./TagPicker.svelte";
import TaskMenu from "./TaskMenu.svelte";
import { type Picker, taskUi } from "./taskUi.svelte.ts";

let { task, sheet = false }: { task: Task; sheet?: boolean } = $props();

const save = (patch: TaskPatch) => tasks.update(task.id, patch);

let parent = $derived(
  task.parentId ? tasks.byId.get(task.parentId) : undefined,
);
let done = $derived(task.status === "done");
let cancelled = $derived(task.status === "cancelled");
let closed = $derived(done || cancelled);
let due = $derived(dueOf(task));
let deadline = $derived(deadlineOf(task));
let time = $derived(due ? dueTime(due) : undefined);

let title = $state("");
let notes = $state("");
let url = $state("");
let timeDraft = $state("");
let deadlineTimeDraft = $state("");
let estimateDraft = $state("");
let deadlineMode = $state<"date" | "event">("date");
let percent = $state(0);
let menuOpen = $state(false);
let slipDays = $derived(slippedDays(task, clock.today));
let slipped = $derived(slipDays.length);
let focused = $derived(task.focus.includes(clock.today));
let running = $derived(sessions.isRunning({ taskId: task.id }));
let goalId = $derived(goalOf(task, tasks.byId));
let goal = $derived(goalId ? goals.byId.get(goalId) : undefined);
let projectId = $derived(projectOf(task, tasks.byId));
let project = $derived(projectId ? projects.byId.get(projectId) : undefined);
let effort = $derived(sessions.taskSpent(task.id));
let open = $state<
  Record<Picker | "time" | "estimate" | "goal" | "project", boolean>
>({
  goal: false,
  project: false,
  date: false,
  deadline: false,
  time: false,
  estimate: false,
  tags: false,
  repeat: false,
  reminder: false,
  link: false,
});

// Local drafts follow the task, except while the field is being edited.
let editing = $state<"title" | "notes" | null>(null);
$effect.pre(() => {
  if (editing !== "title") title = task.title;
  if (editing !== "notes") notes = task.notes ?? "";
  percent = task.progress ?? 0;
});

// A picker opens on the saved value, whatever an Escape left in its draft.
$effect.pre(() => {
  void [open.time, open.link, open.estimate, open.deadline];
  url = task.url ?? "";
  timeDraft = time ?? "";
  deadlineTimeDraft = (!task.eventId && deadline && dueTime(deadline)) || "";
  estimateDraft = task.estimateMinutes ? String(task.estimateMinutes) : "";
});

// A shortcut or a swipe asked for a picker.
$effect(() => {
  const p = taskUi.picker;
  if (!p) return;
  taskUi.picker = null;
  // Let the sheet finish opening so the popover anchors in place.
  setTimeout(() => (open[p] = true), sheet ? 250 : 0);
});

// The deadline picker opens on how the deadline is set, and loads the
// events it can be tied to.
const EVENT_WINDOW = 60 * 86_400_000;
$effect(() => {
  if (!open.deadline) return;
  deadlineMode = task.eventId ? "event" : "date";
  const now = Date.now();
  void entries.cover(now, now + EVENT_WINDOW);
});

/** Upcoming one-off events a deadline can fall just before. */
let events = $derived.by(() => {
  const now = Date.now();
  return entries.entries
    .filter((e) => e.title && !e.rrule && e.status !== "cancelled")
    .map((e) => ({
      e,
      start: e.startAt ?? (e.startOn ? fromLocal(e.startOn) : 0),
    }))
    .filter(({ start }) => start >= now && start < now + EVENT_WINDOW)
    .sort((a, b) => a.start - b.start)
    .map(({ e, start }) => ({
      id: e.id,
      title: e.title ?? "",
      when: dueLabel(e.startOn ?? localStamp(start), clock.today),
    }));
});

function changeStatus(status: Task["status"]) {
  if (status === task.status) return;
  void (status === "done" || done
    ? toggleDone([task.id])
    : setStatus([task.id], status));
}

function commitDeadlineTime() {
  if (!deadline || task.eventId) return;
  const day = dueDay(deadline);
  const next = deadlineTimeDraft ? `${day}T${deadlineTimeDraft}` : day;
  if (next !== deadline) void setDeadline([task.id], next);
}

function commitEstimate(minutes: number | null) {
  open.estimate = false;
  if ((minutes ?? undefined) !== task.estimateMinutes)
    void save({ estimateMinutes: minutes });
}

function changeRepeat(rrule: string | null) {
  open.repeat = false;
  // A repeating task needs a date to repeat from.
  if (rrule && !due) void save({ rrule, ...dueFields(clock.today) });
  else void save(rrule ? { rrule } : { rrule: null, repeatFrom: null });
}

function commitTitle() {
  editing = null;
  const next = title.replace(/\s+/g, " ").trim();
  if (next && next !== task.title) void save({ title: next });
  else title = task.title;
}

let notesTimer: ReturnType<typeof setTimeout> | undefined;
let notesField = $state<HTMLTextAreaElement>();
/** Notes with mentions read with chips until they are edited. */
let notesRead = $derived(editing !== "notes" && mentioned(notes).length > 0);
async function editNotes() {
  editing = "notes";
  await tick();
  notesField?.focus();
}
function commitNotes() {
  clearTimeout(notesTimer);
  if (notes !== (task.notes ?? "")) void save({ notes: notes || null });
}

function commitUrl() {
  const next = url.trim();
  const value = next && !/^https?:\/\//i.test(next) ? `https://${next}` : next;
  if (value !== (task.url ?? "")) void save({ url: value || null });
  open.link = false;
}

function commitTime(value: string | null) {
  open.time = false;
  if ((value ?? "") !== (time ?? "")) void setTime(task.id, value);
}

function commitEstimateDraft() {
  const n = Number.parseInt(estimateDraft, 10);
  commitEstimate(n > 0 ? n : null);
}

/** What a picker's typed draft applies when it closes. */
const commits: Partial<Record<keyof typeof open, () => void>> = {
  time: () => commitTime(timeDraft || null),
  estimate: commitEstimateDraft,
  link: commitUrl,
  deadline: commitDeadlineTime,
};

function created(ms: number): string {
  return new Date(ms).toLocaleDateString("en-GB", {
    day: "numeric",
    month: "short",
    year: "numeric",
  });
}

const statusOptions = (["todo", "doing", "done"] as const).map((s) => ({
  value: s,
  label: statusLabels[s],
}));
const repeatFromOptions: { value: RepeatFrom; label: string }[] = [
  { value: "due", label: "Schedule" },
  { value: "done", label: "Completion" },
];
const estimates = [15, 30, 45, 60, 90, 120, 180, 240];
</script>

<!-- One property: a label on the left, its value on the right. -->
{#snippet row(Icon: IconComponent, label: string, value: Snippet)}
  <dt class="flex h-ctl-sm items-center gap-2 text-sm text-fg-subtle touch:h-ctl-md">
    <Icon class="size-icon shrink-0" strokeWidth={1.75} />
    {label}
  </dt>
  <dd class="flex min-w-0 items-center">{@render value()}</dd>
{/snippet}

<!-- A property edited in a popover. Unset values read as a muted "Add". -->
{#snippet field(key: Picker | "time" | "estimate" | "goal" | "project", value: string | Snippet | undefined, content: Snippet, tone?: string)}
  <Popover bind:open={open[key]} oncommit={commits[key]} class="p-1.5">
    {#snippet trigger({ props })}
      <button
        {...props}
        type="button"
        class={cn(
          "-ml-2 flex h-ctl-sm min-w-0 flex-1 items-center gap-1.5 rounded-md px-2 text-left text-base outline-none hover:bg-hover focus-visible:bg-hover data-[state=open]:bg-hover touch:h-ctl-md",
          value ? "text-fg" : "text-fg-subtle",
          tone,
        )}
      >
        {#if typeof value === "function"}{@render value()}{:else}<span class="truncate">{value ?? "Add"}</span>{/if}
      </button>
    {/snippet}
    {@render content()}
  </Popover>
{/snippet}

{#snippet statusValue()}
  {#if cancelled}
    <span class="flex flex-1 items-center gap-1.5 text-base text-fg-muted">
      <Ban class="size-icon" strokeWidth={1.75} />Cancelled
    </span>
    <Button size="sm" variant="ghost" onclick={() => setStatus([task.id], "todo")}>Reopen</Button>
  {:else}
    <SegmentedControl
      size="sm"
      label="Status"
      options={statusOptions}
      bind:value={() => task.status, changeStatus}
      class="-ml-0.5 w-full"
    />
  {/if}
{/snippet}
{#snippet progressValue()}
  <ProgressSlider
    bind:value={percent}
    label="Progress"
    muted={task.progress === undefined}
    oncommit={(v) => save({ progress: v })}
    class="-ml-1.5 flex-1"
  />
  <span class={cn("w-11 shrink-0 text-right text-sm tabular-nums", task.progress === undefined ? "text-fg-subtle" : "text-fg-muted")}>
    {task.progress === undefined ? "None" : `${percent}%`}
  </span>
{/snippet}
{#snippet dateValue()}
  {@render field(
    "date",
    due ? dueLabel(dueDay(due), clock.today) : undefined,
    dateContent,
    due && !closed ? { overdue: "text-danger", today: "text-accent", future: "" }[dueState(due, clock.today)] : undefined,
  )}
{/snippet}
{#snippet deadlineLabel()}
  {#if task.event && deadline}
    <span class="truncate">Before {task.event.title}</span>
    <span class="shrink-0 text-fg-subtle">{dueLabel(deadline, clock.today)}</span>
  {:else if deadline}
    <span class="truncate">{dueLabel(deadline, clock.today)}</span>
  {/if}
{/snippet}
{#snippet deadlineValue()}
  {@render field(
    "deadline",
    deadline ? deadlineLabel : undefined,
    deadlineContent,
    deadline && !closed && dueState(deadline, clock.today) !== "future" ? "text-danger" : undefined,
  )}
{/snippet}
{#snippet estimateValue()}
  {@render field("estimate", task.estimateMinutes ? durationLabel(task.estimateMinutes) : undefined, estimateContent)}
{/snippet}
{#snippet goalValue()}
  {@render field("goal", goal ? `${goal.title}${task.goalId ? "" : " (from parent)"}` : undefined, goalContent, goal ? "text-goal" : undefined)}
{/snippet}
{#snippet projectValue()}
  {@render field("project", project ? projectLabel : undefined, projectContent)}
{/snippet}
{#snippet projectLabel()}
  {#if project}
    <ProjectMark {project} />
    <span class="truncate">{project.title}{task.projectId ? "" : " (from parent)"}</span>
  {/if}
{/snippet}
{#snippet projectContent()}
  <div class="flex max-h-72 w-64 flex-col overflow-y-auto">
    {#each projects.active as p (p.id)}
      <OptionItem label={p.title} icon={lookIcon(p.icon)} checked={task.projectId === p.id} onclick={() => { void save({ projectId: p.id }); open.project = false; }} />
    {:else}
      <p class="px-2 py-3 text-sm text-fg-subtle">No active projects. Start one on the Projects page.</p>
    {/each}
    {#if task.projectId}
      <div class="border-t border-border pt-1">
        <OptionItem icon={X} label="Remove from project" onclick={() => { void save({ projectId: null }); open.project = false; }} />
      </div>
    {/if}
  </div>
{/snippet}
{#snippet spentValue()}
  <span class="flex-1 text-base tabular-nums {running ? 'text-focus' : effort ? 'text-fg' : 'text-fg-subtle'}">
    {effort >= 60_000 ? duration(effort) : running ? "Running" : "None yet"}<span class="text-fg-muted">{task.estimateMinutes && effort >= 60_000 ? ` of ${durationLabel(task.estimateMinutes)}` : ""}</span>
  </span>
  <Button size="sm" variant="ghost" onclick={() => sessionUi.log({ taskId: task.id })}>Log</Button>
{/snippet}
{#snippet goalContent()}
  <div class="flex max-h-72 w-64 flex-col overflow-y-auto">
    {#each goals.active as g (g.id)}
      <OptionItem label={g.title} icon={lookIcon(g.icon)} checked={task.goalId === g.id} onclick={() => { void save({ goalId: g.id }); open.goal = false; }} />
    {:else}
      <p class="px-2 py-3 text-sm text-fg-subtle">No active goals. Set one on the Goals page.</p>
    {/each}
    {#if task.goalId}
      <div class="border-t border-border pt-1">
        <OptionItem icon={X} label="Remove goal" onclick={() => { void save({ goalId: null }); open.goal = false; }} />
      </div>
    {/if}
  </div>
{/snippet}
{#snippet timeValue()}{@render field("time", time, timeContent)}{/snippet}
{#snippet reminderValue()}{@render field("reminder", describeReminders(task.reminders) || undefined, reminderContent)}{/snippet}
{#snippet repeatValue()}{@render field("repeat", task.rrule ? describeRecurrence(task.rrule) : undefined, repeatContent)}{/snippet}
{#snippet repeatFromValue()}
  <SegmentedControl
    size="sm"
    label="Repeat from"
    options={repeatFromOptions}
    bind:value={() => task.repeatFrom ?? "due", (repeatFrom) => save({ repeatFrom })}
    class="-ml-0.5 w-full"
  />
{/snippet}
{#snippet tagChips()}
  <span class="flex min-w-0 flex-wrap gap-1 py-1">
    {#each task.tagIds as id (id)}<Tag tag={tags.path(id)} />{/each}
  </span>
{/snippet}
{#snippet tagsValue()}{@render field("tags", task.tagIds.length ? tagChips : undefined, tagsContent)}{/snippet}
{#snippet linkValue()}
  {@render field("link", task.url ? linkHost(task.url) : undefined, linkContent)}
  {#if task.url}
    <a
      href={task.url}
      target="_blank"
      rel="noopener noreferrer"
      aria-label="Open link"
      title="Open link"
      class="inline-flex size-ctl-sm shrink-0 items-center justify-center rounded-md text-fg-muted hover:bg-hover hover:text-fg touch:size-ctl-md"
    >
      <ExternalLink class="size-icon" strokeWidth={1.75} />
    </a>
  {/if}
{/snippet}

{#snippet dateContent()}
  <DatePicker
    value={due}
    onchange={(day) => {
      void setDue([task.id], day);
      open.date = false;
    }}
  />
{/snippet}
{#snippet deadlineContent()}
  <div class="flex w-64 flex-col gap-2">
    <SegmentedControl
      size="sm"
      label="Deadline"
      options={[
        { value: "date", label: "Date" },
        { value: "event", label: "Before event" },
      ]}
      bind:value={deadlineMode}
    />
    {#if deadlineMode === "date"}
      <DatePicker
        value={task.eventId ? undefined : deadline}
        clearLabel="Remove deadline"
        onchange={(day) => {
          void setDeadline([task.id], day && withDay(task.eventId ? undefined : deadline, day));
          open.deadline = false;
        }}
      />
      {#if deadline && !task.eventId}
        <div class="flex items-center gap-2 border-t border-border pt-2">
          <span class="text-sm text-fg-subtle">At</span>
          <Input
            bind:value={deadlineTimeDraft}
            size="sm"
            type="time"
            step={900}
            aria-label="Deadline time"
            class="flex-1"
            onchange={commitDeadlineTime}
          />
          {#if deadlineTimeDraft}
            <IconButton size="sm" icon={X} label="Remove time" onclick={() => { deadlineTimeDraft = ""; commitDeadlineTime(); }} />
          {/if}
        </div>
      {/if}
    {:else}
      <div class="flex max-h-72 flex-col overflow-y-auto">
        {#each events as e (e.id)}
          <OptionItem
            label={e.title}
            hint={e.when}
            checked={task.eventId === e.id}
            onclick={() => {
              void setDeadlineEvent([task.id], e.id);
              open.deadline = false;
            }}
          />
        {:else}
          <p class="px-2 py-3 text-sm text-fg-subtle">No events in the next 60 days.</p>
        {/each}
      </div>
      {#if task.eventId}
        <div class="border-t border-border pt-1">
          <OptionItem
            icon={CalendarX}
            label="Remove deadline"
            onclick={() => {
              void setDeadline([task.id], null);
              open.deadline = false;
            }}
          />
        </div>
      {/if}
    {/if}
  </div>
{/snippet}
{#snippet estimateContent()}
  <div class="flex w-56 flex-col gap-2">
    <div class="flex flex-col">
      {#each estimates as m (m)}
        <OptionItem label={durationLabel(m)} checked={task.estimateMinutes === m} onclick={() => commitEstimate(m)} />
      {/each}
    </div>
    <form
      class="border-t border-border pt-2"
      onsubmit={(e) => {
        e.preventDefault();
        commitEstimateDraft();
      }}
    >
      <Input bind:value={estimateDraft} size="sm" type="number" min={1} placeholder="Other, in minutes" aria-label="Minutes" />
    </form>
    {#if task.estimateMinutes}
      <div class="border-t border-border pt-1">
        <OptionItem icon={X} label="Remove estimate" onclick={() => commitEstimate(null)} />
      </div>
    {/if}
  </div>
{/snippet}
{#snippet timeContent()}
  <form
    class="flex w-56 items-center gap-1"
    onsubmit={(e) => {
      e.preventDefault();
      commitTime(timeDraft || null);
    }}
  >
    <!-- svelte-ignore a11y_autofocus -->
    <Input bind:value={timeDraft} size="sm" type="time" step={900} aria-label="Time" class="flex-1" autofocus />
    {#if time}
      <IconButton size="sm" icon={X} label="Remove time" onclick={() => commitTime(null)} />
    {/if}
  </form>
{/snippet}
{#snippet reminderContent()}
  <ReminderPicker due={due ?? ""} value={task.reminders} onchange={(r) => save({ reminders: r })} />
{/snippet}
{#snippet repeatContent()}
  <RecurrencePicker value={task.rrule} onchange={changeRepeat} />
{/snippet}
{#snippet tagsContent()}
  <TagPicker selected={task.tagIds} ontoggle={(id) => toggleTag([task.id], id)} />
{/snippet}
{#snippet linkContent()}
  <form
    class="flex w-72 items-center gap-1"
    onsubmit={(e) => {
      e.preventDefault();
      commitUrl();
    }}
  >
    <!-- svelte-ignore a11y_autofocus -->
    <Input bind:value={url} size="sm" type="url" placeholder="https://" aria-label="Link" class="flex-1" autofocus />
    {#if task.url}
      <IconButton size="sm" icon={X} label="Remove link" onclick={() => { url = ""; commitUrl(); }} />
    {/if}
  </form>
{/snippet}

<Pane>
  {#snippet header()}
    {#if parent}
      <Button size="sm" variant="ghost" icon={CornerLeftUp} class="min-w-0 -ml-2 text-fg-muted" onclick={() => taskUi.open(parent.id)}>
        <span class="truncate">{parent.title}</span>
      </Button>
    {/if}
    <Toolbar label="Task actions" class="ml-auto">
      {#if !closed}
        <IconButton icon={Focus} label={focused ? "Remove from focus" : "Focus today"} pressed={focused}
          class={focused ? "text-focus" : ""} onclick={() => tasks.setFocus(task.id, clock.today, !focused)} />
        <IconButton icon={running ? Square : Play} label={running ? "Stop session" : "Start session"} pressed={running}
          class={running ? "text-focus [&_svg]:fill-current" : ""} onclick={() => sessions.toggle({ taskId: task.id })} />
      {/if}
      <Menu>
        {#snippet trigger({ props })}
          <IconButton
            {...props}
            icon={Flag}
            label="Priority: {priorityLabels[task.priority]}"
            class={task.priority === "none" ? "" : `${priorityTone[task.priority]} [&_svg]:fill-current`}
          />
        {/snippet}
        {#each priorities as p (p)}
          <MenuCheckItem
            label={priorityLabels[p]}
            shortcut={priorityKeys[p]}
            checked={task.priority === p}
            onSelect={() => setPriority([task.id], p)}
          />
        {/each}
      </Menu>
      <Menu bind:open={menuOpen}>
        {#snippet trigger({ props })}
          <IconButton {...props} icon={Ellipsis} label="More" />
        {/snippet}
        <TaskMenu {task} showOpen={false} close={() => (menuOpen = false)} />
      </Menu>
      <IconButton icon={X} label="Close" shortcut="esc" onclick={() => taskUi.close()} />
    </Toolbar>
  {/snippet}

  <div class="flex items-start gap-3">
    <Checkbox
      checked={closed}
      {cancelled}
      progress={task.status === "doing"}
      percent={task.progress}
      label={closed ? "Reopen" : "Complete"}
      class="mt-1 touch:mt-0.5"
      onchange={() => toggleDone([task.id])}
    />
    <Textarea
      bind:value={title}
      aria-label="Title"
      maxHeight={400}
      class={cn("text-lg font-semibold", closed && "text-fg-muted", cancelled && "line-through")}
      onfocus={() => (editing = "title")}
      onblur={commitTitle}
      onkeydown={(e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          e.currentTarget.blur();
        } else if (e.key === "Escape") {
          title = task.title;
          e.currentTarget.blur();
        }
      }}
    />
  </div>

  <dl class="mt-4 grid grid-cols-[6.25rem_minmax(0,1fr)] gap-x-2 gap-y-0.5">
    {@render row(CircleDot, "Status", statusValue)}
    {#if !closed}{@render row(ChartNoAxesColumn, "Progress", progressValue)}{/if}
    {@render row(CalendarIcon, "Plan for", dateValue)}
    {@render row(Hourglass, "Deadline", deadlineValue)}
    {#if due}
      {@render row(Clock, "Time", timeValue)}
      {@render row(Bell, "Remind", reminderValue)}
    {/if}
    {@render row(Timer, "Estimate", estimateValue)}
    {@render row(Clock, "Spent", spentValue)}
    {@render row(FolderKanban, "Project", projectValue)}
    {@render row(GoalIcon, "Goal", goalValue)}
    {@render row(Repeat, "Repeat", repeatValue)}
    {#if task.rrule}{@render row(Repeat, "Next from", repeatFromValue)}{/if}
    {@render row(TagIcon, "Tags", tagsValue)}
    {@render row(Link, "Link", linkValue)}
  </dl>

  {#if slipped && !closed}
    <div class={cn("mt-3 rounded-md px-3 py-2 text-sm", slipped >= SLIP_LIMIT ? "bg-streak/10" : "bg-fill")}>
      <p class={slipped >= SLIP_LIMIT ? "font-medium text-streak" : "text-fg-muted"}>
        Postponed {slipped}×, first planned for {parseDay(slipDays[0]).toLocaleDateString("en-GB", { day: "numeric", month: "short" })}
      </p>
      {#if slipped >= SLIP_LIMIT}
        <p class="mt-0.5 text-fg-muted">It keeps slipping. Break it into subtasks below, book time for it, or let it go.</p>
        <div class="mt-2 flex gap-2">
          <Button size="sm" onclick={() => addBlockFor({ taskId: task.id })}>Book time</Button>
          <Button size="sm" variant="ghost" onclick={() => cancel([task.id])}>Drop it</Button>
        </div>
      {/if}
    </div>
  {/if}

  <div class="mt-4 border-t border-border pt-3">
    {#if notesRead}
      <MentionText text={notes} onedit={editNotes} class="min-h-16 text-base text-fg-muted" />
    {:else}
      <MentionField
        bind:value={notes}
        bind:ref={notesField}
        self={{ kind: "task", id: task.id }}
        placeholder="Add notes…"
        aria-label="Notes"
        maxHeight={480}
        class="min-h-16 text-fg-muted"
        onfocus={() => (editing = "notes")}
        oninput={() => {
          clearTimeout(notesTimer);
          notesTimer = setTimeout(commitNotes, 800);
        }}
        onblur={() => {
          editing = null;
          commitNotes();
        }}
      />
    {/if}
    <MentionedIn of={{ kind: "task", id: task.id }} class="mt-3" />
  </div>

  {#if !task.parentId}
    <div class="mt-3 border-t border-border pt-3"><Subtasks parent={task} /></div>
  {/if}

  <p class="mt-6 text-xs text-fg-subtle">
    Created {created(task.createdAt)}{#if task.closedAt && closed}&nbsp;· {cancelled ? "Cancelled" : "Completed"} {created(task.closedAt)}{/if}
  </p>
</Pane>
