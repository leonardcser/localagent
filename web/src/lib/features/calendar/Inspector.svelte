<script lang="ts">
import ArrowUpRight from "@lucide/svelte/icons/arrow-up-right";
import CalendarPlus from "@lucide/svelte/icons/calendar-plus";
import Trash2 from "@lucide/svelte/icons/trash-2";
import X from "@lucide/svelte/icons/x";
import { onMount, type Snippet, tick } from "svelte";
import type { Task } from "#lib/api/types.ts";
import {
  atMinutes,
  formatMinutes,
  MINUTES_PER_DAY,
  minutesOn,
  parseMinutes,
} from "#lib/domain/calendar.ts";
import { dueDay, dueTime, localDay } from "#lib/domain/dates.ts";
import { blocks } from "#lib/stores/blocks.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Checkbox from "#lib/ui/Checkbox.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import Input from "#lib/ui/Input.svelte";
import Textarea from "#lib/ui/Textarea.svelte";
import Toolbar from "#lib/ui/Toolbar.svelte";
import {
  calendar,
  openTask,
  removeBlock,
  type Selection,
} from "./calendar.svelte.ts";
import TaskPicker from "./TaskPicker.svelte";

let { selection }: { selection: Selection } = $props();

let block = $derived(
  selection.kind === "block"
    ? blocks.all.find((b) => b.id === selection.id)
    : undefined,
);
let task = $derived.by(() => {
  const id = selection.kind === "task" ? selection.id : block?.taskId;
  return id ? tasks.all.find((t) => t.id === id) : undefined;
});
let draft = $derived(selection.kind === "draft" ? selection.draft : undefined);

let heading = $derived(
  draft
    ? draft.type === "block"
      ? "New block"
      : "New task"
    : selection.kind === "block"
      ? "Time block"
      : "Task",
);

// --- Editable time fields, reset whenever the selection changes ------------

let day = $state("");
let from = $state("");
let to = $state("");
let note = $state("");
let title = $state("");
let query = $state("");
let changingTask = $state(false);
let pickerRef = $state<HTMLInputElement>();
let titleRef = $state<HTMLInputElement>();

function load(sel: Selection) {
  changingTask = false;
  query = "";
  title = "";
  if (sel.kind === "draft") {
    const d = sel.draft;
    if (d.type === "block") setSpan(d.start, d.end);
    else {
      day = d.day;
      from = d.minutes !== undefined ? formatMinutes(d.minutes) : "";
      to = "";
    }
    note = "";
  } else if (sel.kind === "block") {
    const b = blocks.all.find((x) => x.id === sel.id);
    if (b) setSpan(b.startAtMs, b.endAtMs);
    note = b?.note ?? "";
  } else {
    const t = tasks.all.find((x) => x.id === sel.id);
    day = t?.due ? dueDay(t.due) : localDay();
    from = t?.due ? (dueTime(t.due) ?? "") : "";
    to = "";
  }
}

function setSpan(start: number, end: number) {
  day = localDay(new Date(start));
  from = formatMinutes(minutesOn(start, day));
  to = formatMinutes(minutesOn(end, day));
}

let loadedFor = "";
$effect.pre(() => {
  const id = JSON.stringify(selection);
  if (id === loadedFor) return;
  loadedFor = id;
  load(selection);
  void tick().then(() => {
    if (selection.kind !== "draft") return;
    (selection.draft.type === "block" ? pickerRef : titleRef)?.focus();
  });
});

// Keep the fields in step with live changes (drag, agent edits) of a block.
$effect(() => {
  if (block && document.activeElement?.tagName !== "INPUT")
    setSpan(block.startAtMs, block.endAtMs);
});

/** The span typed in the fields; an end at or before the start means the next day. */
function span(): { start: number; end: number } | null {
  const a = parseMinutes(from);
  const b = parseMinutes(to);
  if (!day || a === null || b === null) return null;
  const end = b <= a ? b + MINUTES_PER_DAY : b;
  return { start: atMinutes(day, a), end: atMinutes(day, end) };
}

function saveSpan() {
  const s = span();
  if (!s) return;
  if (block) {
    if (s.start !== block.startAtMs || s.end !== block.endAtMs)
      void blocks.update(block.id, { startAtMs: s.start, endAtMs: s.end });
  } else if (draft?.type === "block") {
    calendar.draft({ type: "block", ...s });
  }
}

function saveDue() {
  if (!task || !day) return;
  const m = parseMinutes(from);
  const due = m === null ? day : `${day}T${formatMinutes(m)}`;
  if (due !== task.due) void tasks.update(task.id, { due });
}

async function createBlock(t: Task) {
  const s = span();
  if (!s) return;
  const created = await blocks.add({
    taskId: t.id,
    startAtMs: s.start,
    endAtMs: s.end,
  });
  if (created) calendar.select("block", created.id);
}

async function createTaskThenBlock(name: string) {
  const t = await tasks.add({ title: name });
  if (t) await createBlock(t);
}

async function createTask(e: SubmitEvent) {
  e.preventDefault();
  const name = title.trim();
  if (!name || !day) return;
  const m = parseMinutes(from);
  const t = await tasks.add({
    title: name,
    due: m === null ? day : `${day}T${formatMinutes(m)}`,
  });
  if (t) calendar.select("task", t.id);
}

async function relink(t: Task) {
  if (!block) return;
  changingTask = false;
  await blocks.update(block.id, { taskId: t.id });
}

function saveNote() {
  if (block && note.trim() !== (block.note ?? ""))
    void blocks.update(block.id, { note: note.trim() });
}

/** Plans time for the selected task: an hour at its due time, or at 09:00. */
function planBlock(t: Task) {
  const d = t.due ? dueDay(t.due) : localDay();
  const time = t.due ? dueTime(t.due) : undefined;
  const start = parseMinutes(time ?? "") ?? 9 * 60;
  void blocks
    .add({
      taskId: t.id,
      startAtMs: atMinutes(d, start),
      endAtMs: atMinutes(d, start + 60),
    })
    .then((b) => b && calendar.select("block", b.id));
}

// Close the editor when its block or task disappears (deleted by the agent).
$effect(() => {
  if (selection.kind === "block" && blocks.loaded && !block) calendar.close();
  if (selection.kind === "task" && tasks.loaded && !task) calendar.close();
});

onMount(() => () => saveNote());
</script>

{#snippet field(label: string, control: Snippet)}
  <div class="flex items-center gap-3">
    <span class="w-12 shrink-0 text-sm text-fg-muted">{label}</span>
    <div class="flex min-w-0 flex-1 items-center gap-2">{@render control()}</div>
  </div>
{/snippet}

{#snippet dateField(onchange: () => void)}
  {#snippet control()}
    <Input type="date" bind:value={day} class="flex-1" aria-label="Date" required {onchange} />
  {/snippet}
  {@render field("Date", control)}
{/snippet}

{#snippet spanField()}
  {#snippet control()}
    <Input type="time" step={900} bind:value={from} class="flex-1" aria-label="Start" onchange={saveSpan} />
    <span class="text-fg-subtle">–</span>
    <Input type="time" step={900} bind:value={to} class="flex-1" aria-label="End" onchange={saveSpan} />
  {/snippet}
  {@render field("Time", control)}
{/snippet}

<div class="flex min-h-0 flex-1 flex-col">
  <header class="flex h-13 shrink-0 items-center gap-2 border-b border-border px-4 touch:h-14">
    <h2 class="min-w-0 flex-1 truncate text-base font-semibold">{heading}</h2>
    <Toolbar label="{heading} actions">
      {#if block}
        <IconButton icon={Trash2} label="Delete block" shortcut="backspace" onclick={() => block && removeBlock(block)} />
      {/if}
      <IconButton icon={X} label="Close" shortcut="esc" onclick={() => calendar.close()} />
    </Toolbar>
  </header>

  <div class="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto p-4">
    {#if draft?.type === "block"}
      {@render dateField(saveSpan)}
      {@render spanField()}
      <TaskPicker bind:query bind:ref={pickerRef} onpick={createBlock} oncreate={createTaskThenBlock} />
    {:else if draft?.type === "task"}
      <form class="flex flex-col gap-4" onsubmit={createTask}>
        <Input bind:value={title} bind:ref={titleRef} placeholder="Task name" aria-label="Task name" />
        {@render dateField(() => {})}
        {#snippet timeControl()}
          <Input type="time" step={900} bind:value={from} class="flex-1" aria-label="Time (optional)" />
        {/snippet}
        {@render field("Time", timeControl)}
        <Button type="submit" variant="primary" disabled={!title.trim()} class="self-end">Add task</Button>
      </form>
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

      {#if block}
        {@render dateField(saveSpan)}
        {@render spanField()}
        <Textarea
          bind:value={note}
          placeholder="Note"
          aria-label="Note"
          class="min-h-ctl-md rounded-md bg-fill px-2.5 py-1.5 shadow-[inset_0_0_0_1px_var(--color-border)] focus:shadow-[inset_0_0_0_1px_var(--color-accent),0_0_0_3px_var(--color-selected)]"
          onblur={saveNote}
        />
        {#if changingTask}
          <TaskPicker bind:query onpick={relink} oncreate={async (name) => { const t = await tasks.add({ title: name }); if (t) await relink(t); }} />
        {/if}
        <div class="flex flex-wrap gap-2">
          <Button icon={ArrowUpRight} onclick={() => task && openTask(task.id)}>Open task</Button>
          {#if !changingTask}
            <Button variant="ghost" onclick={() => (changingTask = true)}>Change task</Button>
          {/if}
        </div>
      {:else}
        {@render dateField(saveDue)}
        {#snippet dueTimeControl()}
          <Input type="time" step={900} bind:value={from} class="flex-1" aria-label="Time" onchange={saveDue} />
          {#if from}
            <Button variant="ghost" onclick={() => { from = ""; saveDue(); }}>All day</Button>
          {/if}
        {/snippet}
        {@render field("Time", dueTimeControl)}
        <div class="flex flex-wrap gap-2">
          <Button icon={ArrowUpRight} onclick={() => task && openTask(task.id)}>Open task</Button>
          <Button icon={CalendarPlus} variant="ghost" onclick={() => task && planBlock(task)}>Add time block</Button>
        </div>
      {/if}
    {/if}
  </div>
</div>
