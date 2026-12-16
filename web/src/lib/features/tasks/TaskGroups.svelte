<script lang="ts">
import type { Snippet } from "svelte";
import type { Task, TaskPatch } from "#lib/api/types.ts";
import { withDay } from "#lib/domain/dates.ts";
import { byRules, clampSlot, type RuleCompare } from "#lib/domain/ordering.ts";
import { dueFields, dueOf } from "#lib/domain/taskDates.ts";
import { flatten, type TaskGroup } from "#lib/domain/taskQuery.ts";
import { cn } from "#lib/ui/cn.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import ContextMenu from "#lib/ui/ContextMenu.svelte";
import List from "#lib/ui/List.svelte";
import ListSection from "#lib/ui/ListSection.svelte";
import { sortable } from "#lib/ui/sortable.ts";
import BatchBar from "./BatchBar.svelte";
import { moveTo, patched, setDue } from "./actions.ts";
import { listKeys } from "./keys.ts";
import TaskMenu from "./TaskMenu.svelte";
import TaskRow from "./TaskRow.svelte";
import { taskUi } from "./taskUi.svelte.ts";

let {
  groups,
  label,
  showDate = true,
  hideTag,
  limit = Infinity,
  reorderable = true,
  rules = byRules,
  empty,
}: {
  groups: TaskGroup[];
  label: string;
  /** Rows show their date unless the group says otherwise. */
  showDate?: boolean;
  /** A tag id every row has (the area page), so rows leave it out. */
  hideTag?: string;
  /** Rows rendered before "Show more" (long lists such as the Logbook). */
  limit?: number;
  /** Rows can be dragged among the rows the sort ranks equal (not the Logbook). */
  reorderable?: boolean;
  /** The sort's rules: rows move only among the rows they rank equal. */
  rules?: RuleCompare;
  /** Rendered under a group with no tasks (empty agenda days). */
  empty?: Snippet<[TaskGroup]>;
} = $props();

let shown = $state(0);
$effect.pre(() => {
  label;
  shown = limit;
});

let top = $derived(flatten(groups));
/** Rows in display order, with the subtasks of expanded rows under them. */
let rows = $derived(
  top.flatMap((t) =>
    taskUi.expanded.has(t.id) ? [t, ...tasks.subtasksOf(t.id)] : [t],
  ),
);
let windowed = $derived.by(() => {
  if (top.length <= shown) return groups;
  let left = shown;
  const out: TaskGroup[] = [];
  for (const g of groups) {
    if (left <= 0) break;
    out.push({ ...g, tasks: g.tasks.slice(0, left) });
    left -= g.tasks.length;
  }
  return out;
});

/**
 * The change a row takes when it moves to `group`: none within its own group,
 * the group's day for a day group (keeping a time of day), null when the
 * group does not take it.
 */
function change(task: Task, group: TaskGroup): TaskPatch | null {
  if (group.tasks.some((t) => t.id === task.id)) return {};
  if (!group.dropDay) return null;
  return dueFields(withDay(dueOf(task), group.dropDay));
}

/** Where a dragged row may go: among its equals, in its group or a day's. */
function place(id: string, key: string, index: number): number | null {
  const group = windowed.find((g) => g.key === key);
  const task = tasks.byId.get(id);
  if (!group || !task) return null;
  const patch = change(task, group);
  if (!patch) return null;
  const others = group.tasks.filter((t) => t.id !== id);
  return clampSlot(others, patched(task, patch), index, rules);
}

/** A row dropped on another day takes the selection along. */
function drop(id: string, key: string, index: number) {
  const group = windowed.find((g) => g.key === key);
  const task = tasks.byId.get(id);
  if (!group || !task) return;
  const patch = change(task, group);
  if (!patch) return;
  const others = group.tasks.filter((t) => t.id !== id);
  moveTo(others, id, index, rules, patch);
  const moved = Object.keys(patch).length > 0;
  const rest = moved ? taskUi.targets(id).filter((t) => t !== id) : [];
  if (rest.length && group.dropDay) void setDue(rest, group.dropDay);
}

/** Keyboard reorder: one step up or down among the row's equals. */
function nudge(id: string, step: 1 | -1) {
  const group = windowed.find((g) => g.tasks.some((t) => t.id === id));
  if (!group) return;
  const i = group.tasks.findIndex((t) => t.id === id);
  const index = place(id, group.key, i + step);
  if (index !== null && index !== i) drop(id, group.key, index);
}

// One context menu for the whole list; the row under the pointer is the target.
let menuOpen = $state(false);
let menuTask = $state<Task | null>(null);

function oncontextmenu(e: MouseEvent) {
  const id = (e.target as HTMLElement).closest<HTMLElement>("[data-task-id]")
    ?.dataset.taskId;
  const task = id ? tasks.byId.get(id) : undefined;
  if (!task) {
    // Not on a row: let the browser show its own menu.
    e.stopPropagation();
    return;
  }
  menuTask = task;
  if (!taskUi.selected.has(task.id)) taskUi.selected = new Set([task.id]);
  taskUi.cursor = task.id;
}
</script>

<svelte:window onkeydown={(e) => listKeys(e, rows, reorderable ? nudge : undefined)} />

{#snippet groupRows(group: TaskGroup)}
  <!-- Empty day groups keep a slim list, so a row can be dropped on the day. -->
  <List
    label={group.title || label}
    data-sort-list={reorderable ? group.key : undefined}
    class={cn(
      "relative isolate before:absolute before:inset-y-0 before:inset-x-[calc(var(--spacing-gutter)-0.5rem)] before:-z-1 before:rounded-md before:bg-selected before:opacity-0 before:transition-opacity data-sort-over:before:opacity-100",
      reorderable && group.dropDay && group.tasks.length === 0 && "min-h-2 data-sort-over:min-h-row",
    )}
  >
    {#each group.tasks as task (task.id)}
      <TaskRow {task} {rows} showDate={group.showDate ?? showDate} hideTag={group.area ?? hideTag} triage={group.triage} />
    {/each}
  </List>
{/snippet}

<ContextMenu bind:open={menuOpen}>
  {#snippet menu()}
    {#if menuTask}<TaskMenu task={menuTask} close={() => (menuOpen = false)} />{/if}
  {/snippet}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div {oncontextmenu} {@attach reorderable ? sortable({ place, drop }) : undefined}>
    {#each windowed as group (group.key)}
      <div data-day={group.day} class={cn("scroll-mt-2", group.title && group.tasks.length === 0 ? "not-first:pt-3" : "not-first:pt-section")}>
      {#if group.title}
        <ListSection
          title={group.title}
          count={group.tasks.length || undefined}
          tone={group.tasks.length ? group.tone : "muted"}
        >
          {#if group.tasks.length || (reorderable && group.dropDay)}
            {@render groupRows(group)}
          {/if}
          {#if !group.tasks.length && empty}
            {@render empty(group)}
          {/if}
        </ListSection>
      {:else}
        {@render groupRows(group)}
      {/if}
      </div>
    {/each}
  </div>
</ContextMenu>

{#if top.length > shown}
  <div class="flex justify-center pt-4">
    <Button size="sm" variant="ghost" onclick={() => (shown += 200)}>
      Show {Math.min(200, top.length - shown)} more
    </Button>
  </div>
{/if}

<BatchBar />
