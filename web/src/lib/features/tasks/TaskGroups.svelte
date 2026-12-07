<script lang="ts">
import type { Snippet } from "svelte";
import type { Task } from "#lib/api/types.ts";
import { byRules, clampSlot, type RuleCompare } from "#lib/domain/ordering.ts";
import { flatten, type TaskGroup } from "#lib/domain/taskQuery.ts";
import { cn } from "#lib/ui/cn.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import ContextMenu from "#lib/ui/ContextMenu.svelte";
import List from "#lib/ui/List.svelte";
import ListSection from "#lib/ui/ListSection.svelte";
import { sortable } from "#lib/ui/sortable.ts";
import BatchBar from "./BatchBar.svelte";
import { moveTo, setDue } from "./actions.ts";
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
  /** A tag every row has (the area page), so rows leave it out. */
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

let rows = $derived(flatten(groups));
let windowed = $derived.by(() => {
  if (rows.length <= shown) return groups;
  let left = shown;
  const out: TaskGroup[] = [];
  for (const g of groups) {
    if (left <= 0) break;
    out.push({ ...g, tasks: g.tasks.slice(0, left) });
    left -= g.tasks.length;
  }
  return out;
});

/** Where a dragged row may go: only within its own group, among its equals. */
function place(id: string, key: string, index: number): number | null {
  const group = windowed.find((g) => g.key === key);
  const task = group?.tasks.find((t) => t.id === id);
  if (!group || !task) return null;
  const others = group.tasks.filter((t) => t.id !== id);
  return clampSlot(others, task, index, rules);
}

function drop(id: string, key: string, index: number) {
  const group = windowed.find((g) => g.key === key);
  if (!group) return;
  moveTo(
    group.tasks.filter((t) => t.id !== id),
    id,
    index,
    rules,
  );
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
  <List label={group.title || label} data-sort-list={reorderable ? group.key : undefined}>
    {#each group.tasks as task (task.id)}
      <TaskRow {task} {rows} showDate={group.showDate ?? showDate} hideTag={group.area ?? hideTag} />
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
          {#snippet actions()}
            {#if group.key === "overdue"}
              <Button
                size="sm"
                variant="ghost"
                onclick={() => setDue(group.tasks.map((t) => t.id), tasks.today)}>Move to today</Button
              >
            {/if}
          {/snippet}
          {#if group.tasks.length}
            {@render groupRows(group)}
          {:else if empty}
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

{#if rows.length > shown}
  <div class="flex justify-center pt-4">
    <Button size="sm" variant="ghost" onclick={() => (shown += 200)}>
      Show {Math.min(200, rows.length - shown)} more
    </Button>
  </div>
{/if}

<BatchBar />
