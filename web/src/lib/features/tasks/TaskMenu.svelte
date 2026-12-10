<script lang="ts">
import CalendarIcon from "@lucide/svelte/icons/calendar";
import CalendarClock from "@lucide/svelte/icons/calendar-clock";
import CalendarX from "@lucide/svelte/icons/calendar-x";
import Check from "@lucide/svelte/icons/check";
import CircleDot from "@lucide/svelte/icons/circle-dot";
import Flag from "@lucide/svelte/icons/flag";
import FlagOff from "@lucide/svelte/icons/flag-off";
import PanelRight from "@lucide/svelte/icons/panel-right";
import RotateCcw from "@lucide/svelte/icons/rotate-ccw";
import PencilLine from "@lucide/svelte/icons/pencil-line";
import Star from "@lucide/svelte/icons/star";
import TagIcon from "@lucide/svelte/icons/tag";
import Trash2 from "@lucide/svelte/icons/trash-2";
import X from "@lucide/svelte/icons/x";
import type { Task } from "#lib/api/types.ts";
import { dateShortcuts, dueDay } from "#lib/domain/dates.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Calendar from "#lib/ui/Calendar.svelte";
import MenuCheckItem from "#lib/ui/MenuCheckItem.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import MenuSeparator from "#lib/ui/MenuSeparator.svelte";
import MenuSub from "#lib/ui/MenuSub.svelte";
import {
  remove,
  setDue,
  setProgress,
  setStatus,
  statusLabels,
  toggleDone,
  toggleFlag,
  toggleTag,
} from "./actions.ts";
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
let allFlagged = $derived(list.every((t) => t.flagged));
let shortcuts = $derived(dateShortcuts(tasks.today).slice(1));
let allAre = (status: Task["status"]) => list.every((t) => t.status === status);
let statusHint = $derived(
  many
    ? undefined
    : task.progress !== undefined
      ? `${task.progress}%`
      : statusLabels[task.status],
);
const steps = [25, 50, 75];
let tagCount = (tag: string) =>
  list.filter((t) => t.tags?.includes(tag)).length;
</script>

{#if many}
  <p class="px-2 pt-1 pb-1.5 text-sm text-fg-subtle">{ids.length} tasks</p>
{:else if showOpen}
  <MenuItem icon={PanelRight} label="Open" shortcut="enter" onSelect={() => taskUi.open(task.id)} />
  <MenuSeparator />
{/if}
<MenuItem
  icon={allDone ? RotateCcw : Check}
  label={allDone ? "Mark as to do" : "Complete"}
  shortcut="mod+enter"
  onSelect={() => toggleDone(ids)}
/>
<MenuSub icon={CircleDot} label="Status" hint={statusHint}>
  <MenuCheckItem label="To do" checked={allAre("todo")} onSelect={() => setStatus(ids, "todo")} />
  <MenuCheckItem label="In progress" shortcut="s" checked={allAre("doing")} onSelect={() => setStatus(ids, "doing")} />
  <MenuCheckItem label="Done" shortcut="mod+enter" checked={allDone} onSelect={() => !allDone && toggleDone(ids)} />
  {#if !allDone}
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
<MenuItem
  icon={allFlagged ? FlagOff : Flag}
  label={allFlagged ? "Unflag" : "Flag"}
  shortcut="f"
  onSelect={() => toggleFlag(ids)}
/>
<MenuSub icon={TagIcon} label="Tags" class="max-h-80 overflow-y-auto">
  {#each tasks.allTags as tag (tag)}
    {@const n = tagCount(tag)}
    <MenuCheckItem
      label={tag.replaceAll("::", " / ")}
      checked={n === list.length}
      indeterminate={n > 0 && n < list.length}
      closeOnSelect={false}
      onSelect={() => toggleTag(ids, tag)}
    />
  {/each}
  {#if !many}
    {#if tasks.allTags.length}<MenuSeparator />{/if}
    <MenuItem icon={PencilLine} label="New tag…" shortcut="#" onSelect={() => taskUi.open(task.id, "tags")} />
  {/if}
</MenuSub>
<MenuSeparator />
<MenuItem icon={Star} label="Today" shortcut="t" onSelect={() => setDue(ids, tasks.today)} />
<MenuSub icon={CalendarIcon} label="Schedule" class="p-2">
  <div class="flex flex-col pb-2">
    {#each shortcuts as s (s.label)}
      <MenuItem label={s.label} onSelect={() => setDue(ids, s.day)} />
    {/each}
  </div>
  <Calendar
    value={!many && task.due ? dueDay(task.due) : undefined}
    onselect={(day) => {
      void setDue(ids, day);
      close();
    }}
  />
</MenuSub>
{#if list.some((t) => t.due)}
  <MenuItem icon={CalendarX} label="Remove date" onSelect={() => setDue(ids, null)} />
{/if}
{#if !many && !allDone}
  <MenuItem icon={CalendarClock} label="Add time block" onSelect={() => addBlockFor(task)} />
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
