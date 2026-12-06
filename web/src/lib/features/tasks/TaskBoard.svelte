<script lang="ts">
import type { Task } from "#lib/api/types.ts";
import type { BoardColumn } from "#lib/domain/taskQuery.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import { cn } from "#lib/ui/cn.ts";
import ContextMenu from "#lib/ui/ContextMenu.svelte";
import BatchBar from "./BatchBar.svelte";
import { listKeys } from "./keys.ts";
import TaskMenu from "./TaskMenu.svelte";
import TaskRow from "./TaskRow.svelte";
import { taskUi } from "./taskUi.svelte.ts";

let { columns }: { columns: BoardColumn[] } = $props();

let rows = $derived(columns.flatMap((c) => c.tasks));
let dragging = $state<string | null>(null);
let over = $state<Task["status"] | null>(null);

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

function drop(status: Task["status"]) {
  const id = dragging;
  dragging = null;
  over = null;
  if (!id || tasks.byId.get(id)?.status === status) return;
  void tasks.setStatus(taskUi.targets(id), status);
}
</script>

<svelte:window onkeydown={(e) => listKeys(e, rows)} />

<ContextMenu bind:open={menuOpen}>
  {#snippet menu()}
    {#if menuTask}<TaskMenu task={menuTask} close={() => (menuOpen = false)} />{/if}
  {/snippet}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="flex min-h-0 flex-1 snap-x snap-mandatory gap-3 overflow-x-auto px-gutter pt-2 pb-4"
    {oncontextmenu}
  >
    {#each columns as col (col.status)}
      <section
        aria-label={col.title}
        class={cn(
          "flex w-76 shrink-0 snap-start flex-col rounded-lg bg-sidebar transition-shadow touch:w-[calc(100vw-3rem)]",
          over === col.status && "shadow-[inset_0_0_0_1.5px_var(--color-accent)]",
        )}
        ondragover={(e) => {
          if (!dragging) return;
          e.preventDefault();
          over = col.status;
        }}
        ondragleave={(e) => {
          if (!(e.currentTarget as HTMLElement).contains(e.relatedTarget as Node)) over = null;
        }}
        ondrop={(e) => {
          e.preventDefault();
          drop(col.status);
        }}
      >
        <header class="flex h-ctl-md shrink-0 items-center gap-2 px-3">
          <h2 class="text-base font-semibold">{col.title}</h2>
          <span class="text-sm tabular-nums text-fg-subtle">{col.tasks.length}</span>
        </header>
        <div role="list" aria-label={col.title} class="flex min-h-16 flex-col gap-1.5 overflow-y-auto px-2 pb-2">
          {#each col.tasks as task (task.id)}
            <div
              role="presentation"
              draggable="true"
              class={cn("rounded-md", dragging === task.id && "opacity-40")}
              ondragstart={(e) => {
                dragging = task.id;
                e.dataTransfer?.setData("text/plain", task.id);
                if (e.dataTransfer) e.dataTransfer.effectAllowed = "move";
              }}
              ondragend={() => {
                dragging = null;
                over = null;
              }}
            >
              <TaskRow {task} {rows} card />
            </div>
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
