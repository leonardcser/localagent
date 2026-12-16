<script lang="ts">
import type { Task } from "#lib/api/types.ts";
import type { BoardColumn } from "#lib/domain/taskQuery.ts";
import { byRules, clampSlot, type RuleCompare } from "#lib/domain/ordering.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import ContextMenu from "#lib/ui/ContextMenu.svelte";
import { sortable } from "#lib/ui/sortable.ts";
import { moveTo } from "./actions.ts";
import BatchBar from "./BatchBar.svelte";
import { listKeys } from "./keys.ts";
import TaskMenu from "./TaskMenu.svelte";
import TaskRow from "./TaskRow.svelte";
import { taskUi } from "./taskUi.svelte.ts";

let {
  columns,
  rules = byRules,
}: {
  columns: BoardColumn[];
  /** The sort's rules: cards move only among the cards they rank equal. */
  rules?: RuleCompare;
} = $props();

let rows = $derived(columns.flatMap((c) => c.tasks));

let menuOpen = $state(false);
let menuTask = $state<Task | null>(null);

function oncontextmenu(e: MouseEvent) {
  const id = (e.target as HTMLElement).closest<HTMLElement>("[data-task-id]")
    ?.dataset.taskId;
  const task = id ? tasks.byId.get(id) : undefined;
  if (!task) {
    e.stopPropagation();
    return;
  }
  menuTask = task;
  if (!taskUi.selected.has(task.id)) taskUi.selected = new Set([task.id]);
}

/**
 * Where a dragged card may go. Open columns keep their sort, so a card lands
 * among the cards it ranks equal to. Done is sorted by completion: a card
 * dropped there goes on top, and done cards keep their place.
 */
function place(id: string, status: string, index: number): number | null {
  const col = columns.find((c) => c.status === status);
  const task = tasks.byId.get(id);
  if (!col || !task) return null;
  const others = col.tasks.filter((t) => t.id !== id);
  if (col.status === "done")
    return task.status === "done" ? col.tasks.findIndex((t) => t.id === id) : 0;
  return clampSlot(others, task, index, rules);
}

/** Dropping on another column also sets the status (of the selection). */
function drop(id: string, status: string, index: number) {
  const col = columns.find((c) => c.status === status);
  const task = tasks.byId.get(id);
  if (!col || !task) return;
  if (col.status === "done") {
    void tasks.complete(taskUi.targets(id));
    return;
  }
  const others = col.tasks.filter((t) => t.id !== id);
  const moved = task.status !== col.status;
  moveTo(others, id, index, rules, moved ? { status: col.status } : {});
  const rest = moved ? taskUi.targets(id).filter((t) => t !== id) : [];
  if (rest.length) void tasks.setStatus(rest, col.status);
}

/** Keyboard reorder within a card's open column. */
function nudge(id: string, step: 1 | -1) {
  const col = columns.find((c) => c.tasks.some((t) => t.id === id));
  if (!col || col.status === "done") return;
  const i = col.tasks.findIndex((t) => t.id === id);
  const index = place(id, col.status, i + step);
  if (index !== null && index !== i) drop(id, col.status, index);
}
</script>

<svelte:window onkeydown={(e) => listKeys(e, rows, nudge)} />

<ContextMenu bind:open={menuOpen}>
  {#snippet menu()}
    {#if menuTask}<TaskMenu task={menuTask} close={() => (menuOpen = false)} />{/if}
  {/snippet}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="flex min-h-0 flex-1 snap-x snap-mandatory gap-3 overflow-x-auto px-gutter pb-4"
    {oncontextmenu}
    {@attach sortable({ place, drop })}
  >
    {#each columns as col (col.status)}
      <section
        aria-label={col.title}
        class="flex w-76 shrink-0 snap-start flex-col rounded-lg bg-sidebar touch:w-[calc(100vw-3rem)]"
      >
        <header class="flex h-ctl-md shrink-0 items-center gap-2 px-3">
          <h2 class="text-base font-semibold">{col.title}</h2>
          <span class="text-sm tabular-nums text-fg-subtle">{col.tasks.length}</span>
        </header>
        <div role="list" aria-label={col.title} data-sort-list={col.status} class="flex min-h-16 flex-col gap-1.5 overflow-y-auto px-2 pb-2">
          {#each col.tasks as task (task.id)}
            <TaskRow {task} {rows} card />
          {:else}
            <p class="px-2 py-3 text-sm text-fg-subtle">
              {col.status === "doing" ? "Drag a task here to start it." : col.status === "done" ? "Nothing done this week yet." : "No tasks."}
            </p>
          {/each}
        </div>
      </section>
    {/each}
  </div>
</ContextMenu>

<BatchBar />
