<script lang="ts">
import Bell from "@lucide/svelte/icons/bell";
import CalendarIcon from "@lucide/svelte/icons/calendar";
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
import type { Task, TaskPatch } from "#lib/api/types.ts";
import { dueDay, dueLabel, dueState, dueTime } from "#lib/domain/dates.ts";
import { linkHost } from "#lib/domain/quickAdd.ts";
import { shortRecurrence } from "#lib/domain/recurrence.ts";
import { describeReminders } from "#lib/domain/reminders.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Checkbox from "#lib/ui/Checkbox.svelte";
import { cn } from "#lib/ui/cn.ts";
import IconButton from "#lib/ui/IconButton.svelte";
import Input from "#lib/ui/Input.svelte";
import Menu from "#lib/ui/Menu.svelte";
import Popover from "#lib/ui/Popover.svelte";
import Textarea from "#lib/ui/Textarea.svelte";
import Toolbar from "#lib/ui/Toolbar.svelte";
import type { IconComponent } from "#lib/ui/types.ts";
import {
  setDue,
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

let title = $state("");
let notes = $state("");
let url = $state("");
let time = $state("");
let percent = $state(0);
let menuOpen = $state(false);
let open = $state<Record<Picker | "status" | "time", boolean>>({
  date: false,
  time: false,
  tags: false,
  repeat: false,
  reminder: false,
  link: false,
  status: false,
});

// Local drafts follow the task, except while the field is being edited.
let editing = $state<"title" | "notes" | null>(null);
$effect.pre(() => {
  if (editing !== "title") title = task.title;
  if (editing !== "notes") notes = task.description ?? "";
  url = task.url ?? "";
  time = task.due ? (dueTime(task.due) ?? "") : "";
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
  if ((value ?? "") !== (task.due ? (dueTime(task.due) ?? "") : ""))
    void setTime(task.id, value);
}

function created(ms: number): string {
  return new Date(ms).toLocaleDateString("en-GB", {
    day: "numeric",
    month: "short",
    year: "numeric",
  });
}
</script>

{#snippet chip(key: Picker | "status" | "time", icon: IconComponent, label: string, set: boolean, content: import("svelte").Snippet, tone?: string)}
  <Popover bind:open={open[key]} class="p-1.5">
    {#snippet trigger({ props })}
      <Button
        {...props}
        size="sm"
        variant={set ? "secondary" : "ghost"}
        icon={icon}
        class={cn("max-w-full", !set && "text-fg-subtle", tone)}
      >
        <span class="truncate">{label}</span>
      </Button>
    {/snippet}
    {@render content()}
  </Popover>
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
      commitTime(time || null);
    }}
  >
    <!-- svelte-ignore a11y_autofocus -->
    <Input bind:value={time} size="sm" type="time" step={900} aria-label="Time" class="flex-1" autofocus />
    {#if task.due && dueTime(task.due)}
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
      <a
        href={task.url}
        target="_blank"
        rel="noopener noreferrer"
        aria-label="Open link"
        title="Open link"
        class="inline-flex size-ctl-sm shrink-0 items-center justify-center rounded-md text-fg-muted hover:bg-hover hover:text-fg"
      >
        <ExternalLink class="size-icon" strokeWidth={1.75} />
      </a>
      <IconButton size="sm" icon={X} label="Remove link" onclick={() => { url = ""; commitUrl(); }} />
    {/if}
    <Button type="submit" size="sm">Save</Button>
  </form>
{/snippet}
{#snippet statusContent()}
  <div class="flex w-44 flex-col">
    {#each ["todo", "doing", "done"] as const as s (s)}
      <button
        type="button"
        class="flex h-ctl-sm items-center gap-2 rounded-sm px-2 text-left text-base hover:bg-selected touch:h-ctl-md"
        aria-pressed={task.status === s}
        onclick={() => {
          open.status = false;
          if (s !== task.status) void (s === "done" ? toggleDone([task.id]) : tasks.setStatus(task.id, s));
        }}
      >
        <span class="flex-1">{statusLabels[s]}</span>
        {#if task.status === s}<span class="size-1.5 rounded-full bg-accent"></span>{/if}
      </button>
    {/each}
    <div class="mt-1 flex h-ctl-sm items-center gap-2 border-t border-border px-2 pt-1 touch:h-ctl-md">
      <input
        type="range"
        min="0"
        max="100"
        step="5"
        bind:value={percent}
        aria-label="Progress"
        class="min-w-0 flex-1 accent-(--color-accent)"
        onchange={() => save({ progress: percent })}
      />
      <span class="w-9 text-right text-sm tabular-nums text-fg-muted">{percent}%</span>
    </div>
  </div>
{/snippet}

<div class="flex h-full min-h-0 flex-col">
  <header class="box-content flex h-13 shrink-0 items-center gap-2 border-b border-border px-4 touch:h-14">
    {#if parent}
      <Button size="sm" variant="ghost" icon={CornerLeftUp} class="min-w-0 -ml-2 text-fg-muted" onclick={() => taskUi.open(parent.id)}>
        <span class="truncate">{parent.title}</span>
      </Button>
    {:else}
      <span class="text-sm text-fg-subtle">{done ? "Completed" : statusLabels[task.status]}</span>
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
        class="mt-0.5 touch:mt-px"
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

    <div class="mt-3 -ml-1 flex flex-wrap gap-1">
      {@render chip(
        "date",
        CalendarIcon,
        task.due ? dueLabel(dueDay(task.due), tasks.today) : "Date",
        !!task.due,
        dateContent,
        task.due && !done ? { overdue: "text-danger", today: "text-accent", future: "" }[dueState(task.due, tasks.today)] : undefined,
      )}
      {#if task.due}
        {@render chip("time", Clock, dueTime(task.due) ?? "Time", !!dueTime(task.due), timeContent)}
        {@render chip("reminder", Bell, describeReminders(task.reminders) || "Remind", !!task.reminders?.length, reminderContent)}
      {/if}
      {@render chip("repeat", Repeat, task.recurrence ? shortRecurrence(task.recurrence) : "Repeat", !!task.recurrence, repeatContent)}
      {@render chip(
        "tags",
        TagIcon,
        task.tags?.length ? task.tags.map((t) => t.split("::").at(-1)).join(", ") : "Tags",
        !!task.tags?.length,
        tagsContent,
      )}
      {#if task.status === "doing"}
        {@render chip(
          "status",
          CircleDot,
          task.progress === undefined ? "In progress" : `In progress · ${task.progress}%`,
          true,
          statusContent,
          "text-accent",
        )}
      {:else}
        {@render chip("status", CircleDot, done ? "Done" : "Status", done, statusContent)}
      {/if}
      {@render chip("link", Link, task.url ? linkHost(task.url) : "Link", !!task.url, linkContent)}
    </div>

    <Textarea
      bind:value={notes}
      placeholder="Notes"
      aria-label="Notes"
      maxHeight={480}
      class="mt-4 text-fg-muted"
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

    {#if !task.parentId}
      <div class="mt-5"><Subtasks parent={task} /></div>
    {/if}

    <p class="mt-6 text-xs text-fg-subtle">
      Created {created(task.createdAtMs)}{#if task.doneAtMs && done}&nbsp;· Completed {created(task.doneAtMs)}{/if}
    </p>
  </div>
</div>
