<script lang="ts">
import Bell from "@lucide/svelte/icons/bell";
import CalendarIcon from "@lucide/svelte/icons/calendar";
import ChartNoAxesColumn from "@lucide/svelte/icons/chart-no-axes-column";
import CircleDot from "@lucide/svelte/icons/circle-dot";
import Clock from "@lucide/svelte/icons/clock";
import CornerLeftUp from "@lucide/svelte/icons/corner-left-up";
import Ellipsis from "@lucide/svelte/icons/ellipsis";
import ExternalLink from "@lucide/svelte/icons/external-link";
import Flag from "@lucide/svelte/icons/flag";
import Link from "@lucide/svelte/icons/link";
import Repeat from "@lucide/svelte/icons/repeat";
import TagIcon from "@lucide/svelte/icons/tag";
import X from "@lucide/svelte/icons/x";
import type { Snippet } from "svelte";
import type { Task, TaskPatch } from "#lib/api/types.ts";
import { dueDay, dueLabel, dueState, dueTime } from "#lib/domain/dates.ts";
import { linkHost } from "#lib/domain/quickAdd.ts";
import { describeRecurrence } from "#lib/domain/recurrence.ts";
import { describeReminders } from "#lib/domain/reminders.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Checkbox from "#lib/ui/Checkbox.svelte";
import { cn } from "#lib/ui/cn.ts";
import IconButton from "#lib/ui/IconButton.svelte";
import Input from "#lib/ui/Input.svelte";
import Menu from "#lib/ui/Menu.svelte";
import Popover from "#lib/ui/Popover.svelte";
import ProgressSlider from "#lib/ui/ProgressSlider.svelte";
import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
import Tag from "#lib/ui/Tag.svelte";
import Textarea from "#lib/ui/Textarea.svelte";
import Toolbar from "#lib/ui/Toolbar.svelte";
import type { IconComponent } from "#lib/ui/types.ts";
import {
  setDue,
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
let time = $derived(task.due ? dueTime(task.due) : undefined);

let title = $state("");
let notes = $state("");
let url = $state("");
let timeDraft = $state("");
let percent = $state(0);
let menuOpen = $state(false);
let open = $state<Record<Picker | "time", boolean>>({
  date: false,
  time: false,
  tags: false,
  repeat: false,
  reminder: false,
  link: false,
});

// Local drafts follow the task, except while the field is being edited.
let editing = $state<"title" | "notes" | null>(null);
$effect.pre(() => {
  if (editing !== "title") title = task.title;
  if (editing !== "notes") notes = task.description ?? "";
  url = task.url ?? "";
  timeDraft = time ?? "";
  percent = task.progress ?? 0;
});

// A shortcut or a swipe asked for a picker.
$effect(() => {
  const p = taskUi.picker;
  if (!p) return;
  taskUi.picker = null;
  // Let the sheet finish opening so the popover anchors in place.
  setTimeout(() => (open[p] = true), sheet ? 250 : 0);
});

function changeStatus(status: Task["status"]) {
  if (status === task.status) return;
  void (status === "done" || done
    ? toggleDone([task.id])
    : setStatus([task.id], status));
}

function commitTitle() {
  editing = null;
  const next = title.replace(/\s+/g, " ").trim();
  if (next && next !== task.title) void save({ title: next });
  else title = task.title;
}

let notesTimer: ReturnType<typeof setTimeout> | undefined;
function commitNotes() {
  clearTimeout(notesTimer);
  if (notes !== (task.description ?? "")) void save({ description: notes });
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
{#snippet field(key: Picker | "time", value: string | Snippet | undefined, content: Snippet, tone?: string)}
  <Popover bind:open={open[key]} class="p-1.5">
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
  <SegmentedControl
    size="sm"
    label="Status"
    options={statusOptions}
    bind:value={() => task.status, changeStatus}
    class="-ml-0.5 w-full"
  />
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
    task.due ? dueLabel(dueDay(task.due), tasks.today) : undefined,
    dateContent,
    task.due && !done ? { overdue: "text-danger", today: "text-accent", future: "" }[dueState(task.due, tasks.today)] : undefined,
  )}
{/snippet}
{#snippet timeValue()}{@render field("time", time, timeContent)}{/snippet}
{#snippet reminderValue()}{@render field("reminder", describeReminders(task.reminders) || undefined, reminderContent)}{/snippet}
{#snippet repeatValue()}{@render field("repeat", task.recurrence ? describeRecurrence(task.recurrence) : undefined, repeatContent)}{/snippet}
{#snippet tagChips()}
  <span class="flex min-w-0 flex-wrap gap-1 py-1">
    {#each task.tags ?? [] as tag (tag)}<Tag {tag} />{/each}
  </span>
{/snippet}
{#snippet tagsValue()}{@render field("tags", task.tags?.length ? tagChips : undefined, tagsContent)}{/snippet}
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
    value={task.due}
    onchange={(day) => {
      void setDue([task.id], day);
      open.date = false;
    }}
  />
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
    <Button type="submit" size="sm">Save</Button>
  </form>
{/snippet}
{#snippet reminderContent()}
  <ReminderPicker due={task.due ?? ""} value={task.reminders} onchange={(r) => save({ reminders: r })} />
{/snippet}
{#snippet repeatContent()}
  <RecurrencePicker
    value={task.recurrence}
    onchange={(r) => {
      void save(r && !task.due ? { recurrence: r, due: tasks.today } : { recurrence: r });
      open.repeat = false;
    }}
  />
{/snippet}
{#snippet tagsContent()}
  <TagPicker selected={task.tags ?? []} ontoggle={(tag) => toggleTag([task.id], tag)} />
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
    <Button type="submit" size="sm">Save</Button>
  </form>
{/snippet}

<div class="flex h-full min-h-0 flex-col">
  <header class="box-content flex h-13 shrink-0 items-center gap-2 border-b border-border px-4 touch:h-14">
    {#if parent}
      <Button size="sm" variant="ghost" icon={CornerLeftUp} class="min-w-0 -ml-2 text-fg-muted" onclick={() => taskUi.open(parent.id)}>
        <span class="truncate">{parent.title}</span>
      </Button>
    {/if}
    <Toolbar label="Task actions" class="ml-auto">
      <IconButton
        icon={Flag}
        label={task.flagged ? "Unflag" : "Flag"}
        shortcut="f"
        pressed={task.flagged}
        class={task.flagged ? "text-danger [&_svg]:fill-current" : ""}
        onclick={() => save({ flagged: !task.flagged })}
      />
      <Menu bind:open={menuOpen}>
        {#snippet trigger({ props })}
          <IconButton {...props} icon={Ellipsis} label="More" />
        {/snippet}
        <TaskMenu {task} showOpen={false} close={() => (menuOpen = false)} />
      </Menu>
      <IconButton icon={X} label="Close" shortcut="esc" onclick={() => taskUi.close()} />
    </Toolbar>
  </header>

  <div class={cn("min-h-0 flex-1 overflow-y-auto overscroll-contain px-4 pt-4", sheet ? "pb-[calc(env(safe-area-inset-bottom)+1.5rem)]" : "pb-6")}>
    <div class="flex items-start gap-3">
      <Checkbox
        checked={done}
        progress={task.status === "doing"}
        percent={task.progress}
        label={done ? "Reopen" : "Complete"}
        class="mt-1 touch:mt-0.5"
        onchange={() => toggleDone([task.id])}
      />
      <Textarea
        bind:value={title}
        aria-label="Title"
        maxHeight={400}
        class={cn("text-lg font-semibold", done && "text-fg-muted")}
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

    <dl class="mt-4 grid grid-cols-[5.5rem_minmax(0,1fr)] gap-x-2 gap-y-0.5">
      {@render row(CircleDot, "Status", statusValue)}
      {#if !done}{@render row(ChartNoAxesColumn, "Progress", progressValue)}{/if}
      {@render row(CalendarIcon, "Date", dateValue)}
      {#if task.due}
        {@render row(Clock, "Time", timeValue)}
        {@render row(Bell, "Remind", reminderValue)}
      {/if}
      {@render row(Repeat, "Repeat", repeatValue)}
      {@render row(TagIcon, "Tags", tagsValue)}
      {@render row(Link, "Link", linkValue)}
    </dl>

    <div class="mt-4 border-t border-border pt-3">
      <Textarea
        bind:value={notes}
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
    </div>

    {#if !task.parentId}
      <div class="mt-3 border-t border-border pt-3"><Subtasks parent={task} /></div>
    {/if}

    <p class="mt-6 text-xs text-fg-subtle">
      Created {created(task.createdAtMs)}{#if task.doneAtMs && done}&nbsp;· Completed {created(task.doneAtMs)}{/if}
    </p>
  </div>
</div>
