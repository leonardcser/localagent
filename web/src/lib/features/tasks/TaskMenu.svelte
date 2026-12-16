<script lang="ts">
import CalendarIcon from "@lucide/svelte/icons/calendar";
import CalendarClock from "@lucide/svelte/icons/calendar-clock";
import CalendarX from "@lucide/svelte/icons/calendar-x";
import Check from "@lucide/svelte/icons/check";
import CircleDot from "@lucide/svelte/icons/circle-dot";
import ClockPlus from "@lucide/svelte/icons/clock-plus";
import Flag from "@lucide/svelte/icons/flag";
import Focus from "@lucide/svelte/icons/focus";
import Goal from "@lucide/svelte/icons/goal";
import Hourglass from "@lucide/svelte/icons/hourglass";
import ListTree from "@lucide/svelte/icons/list-tree";
import PanelRight from "@lucide/svelte/icons/panel-right";
import RotateCcw from "@lucide/svelte/icons/rotate-ccw";
import Search from "@lucide/svelte/icons/search";
import PencilLine from "@lucide/svelte/icons/pencil-line";
import Play from "@lucide/svelte/icons/play";
import Square from "@lucide/svelte/icons/square";
import Timer from "@lucide/svelte/icons/timer";
import Star from "@lucide/svelte/icons/star";
import TagIcon from "@lucide/svelte/icons/tag";
import Trash2 from "@lucide/svelte/icons/trash-2";
import X from "@lucide/svelte/icons/x";
import FolderKanban from "@lucide/svelte/icons/folder-kanban";
import type { Task, TaskStatus } from "#lib/api/types.ts";
import { dateShortcuts, dueDay, dueLabel } from "#lib/domain/dates.ts";
import { deadlineOf, dueOf } from "#lib/domain/taskDates.ts";
import { SEPARATOR } from "#lib/domain/tags.ts";
import { isOpen, searchTasks } from "#lib/domain/taskQuery.ts";
import { sessionUi } from "#lib/features/sessions/sessionUi.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { goals } from "#lib/stores/goals.svelte.ts";
import { projects } from "#lib/stores/projects.svelte.ts";
import { sessions } from "#lib/stores/sessions.svelte.ts";
import { tags } from "#lib/stores/tags.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Calendar from "#lib/ui/Calendar.svelte";
import Input from "#lib/ui/Input.svelte";
import MenuCheckItem from "#lib/ui/MenuCheckItem.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import MenuSeparator from "#lib/ui/MenuSeparator.svelte";
import MenuSub from "#lib/ui/MenuSub.svelte";
import {
  cancel,
  remove,
  setDeadline,
  setDue,
  setPriority,
  setProgress,
  setStatus,
  statusLabels,
  toggleDone,
  toggleTag,
} from "./actions.ts";
import {
  priorities,
  priorityKeys,
  priorityLabels,
} from "#lib/domain/priority.ts";
import { addBlockFor } from "#lib/features/calendar/calendar.svelte.ts";
import { taskUi } from "./taskUi.svelte.ts";

let {
  task,
  close,
  showOpen = true,
}: {
  task: Task;
  /** Closes the surrounding menu (after picking a calendar day). */
  close: () => void;
  showOpen?: boolean;
} = $props();

let ids = $derived(taskUi.targets(task.id));
let many = $derived(ids.length > 1);
let list = $derived(ids.map((id) => tasks.byId.get(id)).filter((t) => !!t));
let allDone = $derived(list.every((t) => t.status === "done"));
let allClosed = $derived(
  list.every((t) => t.status === "done" || t.status === "cancelled"),
);
let shortcuts = $derived(dateShortcuts(clock.today));
let allAre = (status: TaskStatus) => list.every((t) => t.status === status);
let due = $derived(dueOf(task));
let deadline = $derived(deadlineOf(task));
let tagOptions = $derived(
  tags.all
    .map((t) => ({ id: t.id, path: tags.path(t.id) }))
    .sort((a, b) => a.path.localeCompare(b.path)),
);
let statusHint = $derived(
  many
    ? undefined
    : task.progress !== undefined
      ? `${task.progress}%`
      : statusLabels[task.status],
);
const steps = [25, 50, 75];
let focused = $derived(list.every((t) => t.focus.includes(clock.today)));
let running = $derived(sessions.isRunning({ taskId: task.id }));

/** Open top-level tasks to move under; a task with subtasks stays top-level. */
let parents = $derived(
  list.some((t) => tasks.subtasksOf(t.id).length)
    ? []
    : tasks.all
        .filter((t) => isOpen(t) && !t.parentId && !ids.includes(t.id))
        .sort((a, b) => b.updatedAt - a.updatedAt),
);
let parentQuery = $state("");
let parentRef = $state<HTMLInputElement>();
let parentMatches = $derived(
  parentQuery.trim()
    ? searchTasks(parents, parentQuery, 50, (id) => tags.path(id))
    : parents,
);
$effect(() => parentRef?.focus());
let parent = $derived(
  task.parentId ? tasks.byId.get(task.parentId) : undefined,
);

function moveInto(id: string) {
  void tasks.update(ids, { parentId: id });
  taskUi.setExpanded(id, true);
}

/** Typing stays in the search; Enter picks the first match. */
function searchKeys(e: KeyboardEvent) {
  if (e.key === "Enter" && parentMatches[0]) {
    e.preventDefault();
    moveInto(parentMatches[0].id);
    close();
  } else if (!["ArrowDown", "ArrowUp", "Escape", "Tab"].includes(e.key))
    e.stopPropagation();
}

let tagCount = (id: string) => list.filter((t) => t.tagIds.includes(id)).length;
</script>

{#if many}
  <p class="px-2 pt-1 pb-1.5 text-sm text-fg-subtle">{ids.length} tasks</p>
{:else if showOpen}
  <MenuItem icon={PanelRight} label="Open" shortcut="enter" onSelect={() => taskUi.open(task.id)} />
  <MenuSeparator />
{/if}
<MenuItem
  icon={allClosed ? RotateCcw : Check}
  label={allClosed ? "Reopen" : "Complete"}
  shortcut="mod+enter"
  onSelect={() => toggleDone(ids)}
/>
{#if !allClosed}
  <MenuItem icon={Focus} label={focused ? "Remove from focus" : "Focus today"}
    onSelect={() => { for (const id of ids) tasks.setFocus(id, clock.today, !focused); }} />
{/if}
<MenuSub icon={CircleDot} label="Status" hint={statusHint}>
  <MenuCheckItem label="To do" checked={allAre("todo")} onSelect={() => setStatus(ids, "todo")} />
  <MenuCheckItem label="In progress" shortcut="s" checked={allAre("doing")} onSelect={() => setStatus(ids, "doing")} />
  <MenuCheckItem label="Done" shortcut="mod+enter" checked={allDone} onSelect={() => !allDone && toggleDone(ids)} />
  <MenuCheckItem label="Cancelled" checked={allAre("cancelled")} onSelect={() => !allAre("cancelled") && cancel(ids)} />
  {#if !allClosed}
    <MenuSeparator />
    {#each steps as p (p)}
      <MenuCheckItem
        label="{p}% done"
        checked={list.every((t) => t.progress === p)}
        onSelect={() => setProgress(ids, p)}
      />
    {/each}
    {#if list.some((t) => t.progress !== undefined)}
      <MenuItem icon={X} label="Clear progress" onSelect={() => setProgress(ids, null)} />
    {/if}
  {/if}
</MenuSub>
<MenuSub icon={Flag} label="Priority" hint={many ? undefined : priorityLabels[task.priority]}>
  {#each priorities as p (p)}
    <MenuCheckItem
      label={priorityLabels[p]}
      shortcut={priorityKeys[p]}
      checked={list.every((t) => t.priority === p)}
      onSelect={() => setPriority(ids, p)}
    />
  {/each}
</MenuSub>
<MenuSeparator />
<MenuSub icon={CalendarIcon} label="Plan for" hint={many || !due ? undefined : dueLabel(dueDay(due), clock.today)} class="p-2">
  <div class="flex flex-col pb-2">
    {#each shortcuts as s, i (s.label)}
      <MenuItem icon={i === 0 ? Star : undefined} label={s.label} shortcut={i === 0 ? "t" : undefined} onSelect={() => setDue(ids, s.day)} />
    {/each}
  </div>
  <Calendar
    value={!many && due ? dueDay(due) : undefined}
    onselect={(day) => {
      void setDue(ids, day);
      close();
    }}
  />
  {#if list.some((t) => dueOf(t))}
    <div class="pt-2"><MenuItem icon={CalendarX} label="Remove date" onSelect={() => setDue(ids, null)} /></div>
  {/if}
</MenuSub>
<MenuSub icon={Hourglass} label="Deadline" hint={many || !deadline ? undefined : dueLabel(dueDay(deadline), clock.today)} class="p-2">
  <Calendar
    value={!many && deadline ? dueDay(deadline) : undefined}
    onselect={(day) => {
      void setDeadline(ids, day);
      close();
    }}
  />
  {#if list.some((t) => deadlineOf(t))}
    <div class="pt-2"><MenuItem icon={X} label="Remove deadline" onSelect={() => setDeadline(ids, null)} /></div>
  {/if}
</MenuSub>
<MenuSeparator />
<MenuSub icon={TagIcon} label="Tags" class="max-h-80 overflow-y-auto">
  {#each tagOptions as tag (tag.id)}
    {@const n = tagCount(tag.id)}
    <MenuCheckItem
      label={tag.path.replaceAll(SEPARATOR, " / ")}
      checked={n === list.length}
      indeterminate={n > 0 && n < list.length}
      closeOnSelect={false}
      onSelect={() => toggleTag(ids, tag.id)}
    />
  {/each}
  {#if !many}
    {#if tagOptions.length}<MenuSeparator />{/if}
    <MenuItem icon={PencilLine} label="New tag…" shortcut="#" onSelect={() => taskUi.open(task.id, "tags")} />
  {/if}
</MenuSub>
<MenuSub icon={FolderKanban} label="Project" hint={many ? undefined : task.projectId ? projects.byId.get(task.projectId)?.title : undefined} class="max-h-80 overflow-y-auto">
  {#each projects.active as p (p.id)}
    <MenuCheckItem label={p.title} checked={list.every((t) => t.projectId === p.id)} onSelect={() => tasks.update(ids, { projectId: p.id })} />
  {:else}
    <p class="px-2 py-1.5 text-sm text-fg-subtle">No active projects</p>
  {/each}
  {#if list.some((t) => t.projectId)}
    <MenuSeparator />
    <MenuItem icon={X} label="Remove from project" onSelect={() => tasks.update(ids, { projectId: null })} />
  {/if}
</MenuSub>
<MenuSub icon={Goal} label="Goal" hint={many ? undefined : task.goalId ? goals.byId.get(task.goalId)?.title : undefined} class="max-h-80 overflow-y-auto">
  {#each goals.active as g (g.id)}
    <MenuCheckItem label={g.title} checked={list.every((t) => t.goalId === g.id)} onSelect={() => tasks.update(ids, { goalId: g.id })} />
  {:else}
    <p class="px-2 py-1.5 text-sm text-fg-subtle">No active goals</p>
  {/each}
  {#if list.some((t) => t.goalId)}
    <MenuSeparator />
    <MenuItem icon={X} label="Remove goal" onSelect={() => tasks.update(ids, { goalId: null })} />
  {/if}
</MenuSub>
{#if parents.length || parent}
  <MenuSub icon={ListTree} label="Subtask of" hint={many ? undefined : parent?.title} class="max-h-80 overflow-y-auto">
    {#if parents.length > 8}
      <div class="sticky -top-1 z-10 -mx-1 -mt-1 bg-raised p-1">
        <Input bind:value={parentQuery} bind:ref={parentRef} size="sm" icon={Search} placeholder="Find a task" aria-label="Find a parent task" autocomplete="off" onkeydown={searchKeys} />
      </div>
    {/if}
    {#each parentMatches as p (p.id)}
      <MenuCheckItem label={p.title} checked={list.every((t) => t.parentId === p.id)} onSelect={() => moveInto(p.id)} />
    {:else}
      {#if parents.length}<p class="px-2 py-1.5 text-sm text-fg-subtle">No task matches</p>{/if}
    {/each}
    {#if list.some((t) => t.parentId)}
      {#if parents.length}<MenuSeparator />{/if}
      <MenuItem icon={X} label="Make standalone" onSelect={() => tasks.update(ids, { parentId: null })} />
    {/if}
  </MenuSub>
{/if}
{#if !many && !allClosed}
  <MenuSub icon={Timer} label="Time">
    <MenuItem icon={running ? Square : Play} label={running ? "Stop session" : "Start session"} onSelect={() => sessions.toggle({ taskId: task.id })} />
    <MenuItem icon={ClockPlus} label="Log time…" onSelect={() => sessionUi.log({ taskId: task.id })} />
    <MenuItem icon={CalendarClock} label="Add time block" onSelect={() => addBlockFor({ taskId: task.id })} />
  </MenuSub>
{/if}
<MenuSeparator />
<MenuItem
  icon={Trash2}
  label={many ? `Delete ${ids.length} tasks` : "Delete"}
  shortcut="mod+backspace"
  danger
  onSelect={() => {
    if (taskUi.openId && ids.includes(taskUi.openId)) taskUi.close();
    remove(ids);
    taskUi.clear();
  }}
/>
