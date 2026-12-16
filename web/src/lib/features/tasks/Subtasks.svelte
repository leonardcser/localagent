<script lang="ts">
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import GripVertical from "@lucide/svelte/icons/grip-vertical";
import Plus from "@lucide/svelte/icons/plus";
import X from "@lucide/svelte/icons/x";
import type { Task } from "#lib/api/types.ts";
import { noRules } from "#lib/domain/ordering.ts";
import { dueOf } from "#lib/domain/taskDates.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Checkbox from "#lib/ui/Checkbox.svelte";
import DateChip from "#lib/ui/DateChip.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import { sortable } from "#lib/ui/sortable.ts";
import { moveTo, toggleDone } from "./actions.ts";
import TaskContextMenu from "./TaskContextMenu.svelte";
import { taskUi } from "./taskUi.svelte.ts";

let { parent }: { parent: Task } = $props();

let list = $derived(tasks.subtasksOf(parent.id));
const isClosed = (t: Task) => t.status === "done" || t.status === "cancelled";
let done = $derived(list.filter(isClosed).length);
let draft = $state("");

function add() {
  const title = draft.trim();
  if (!title) return;
  void tasks.add({ title, parentId: parent.id, tagIds: parent.tagIds });
  draft = "";
}

// Subtasks are in the user's order only, so any position is fine.
const place = (_id: string, _list: string, index: number) =>
  Math.max(0, Math.min(list.length - 1, index));

function drop(id: string, _list: string, index: number) {
  moveTo(
    list.filter((t) => t.id !== id),
    id,
    index,
    noRules,
  );
}

function rename(t: Task, title: string) {
  const next = title.trim();
  if (next && next !== t.title) void tasks.update(t.id, { title: next });
}
</script>

<!-- A checklist inside the task. Subtasks are tasks, so each can open on its own. -->
<TaskContextMenu>
  <section aria-label="Subtasks" {@attach sortable({ place, drop })}>
    <h3 class="flex h-ctl-sm items-center gap-2 text-sm font-medium text-fg-muted">
      Subtasks
      {#if list.length}<span class="tabular-nums text-fg-subtle">{done}/{list.length}</span>{/if}
    </h3>
    <ul class="-mx-2 flex flex-col" data-sort-list="subtasks">
      {#each list as t (t.id)}
        {@const due = dueOf(t)}
        <li data-sort-id={t.id} data-task-id={t.id} class="group relative flex min-h-row items-center gap-3 rounded-md px-2 hover:bg-hover">
          {#if list.length > 1}
            <span
              data-sort-handle
              aria-hidden="true"
              title="Drag to reorder"
              class="absolute top-0 -left-3.5 flex h-row w-4 cursor-grab items-center justify-center text-fg-subtle opacity-0 group-hover:opacity-100 touch:opacity-60"
            >
              <GripVertical class="size-3.5" strokeWidth={1.75} />
            </span>
          {/if}
          <Checkbox
            checked={isClosed(t)}
            cancelled={t.status === "cancelled"}
            progress={t.status === "doing"}
            percent={t.progress}
            label={isClosed(t) ? `Reopen ${t.title}` : `Complete ${t.title}`}
            onchange={() => toggleDone([t.id])}
          />
          <input
            value={t.title}
            aria-label="Subtask title"
            class="h-row min-w-0 flex-1 text-ellipsis bg-transparent text-base outline-none {isClosed(t) ? 'text-fg-subtle' : 'text-fg'} {t.status === 'cancelled' ? 'line-through' : ''}"
            onkeydown={(e) => {
              if (e.key === "Enter") e.currentTarget.blur();
              if (e.key === "Escape") {
                e.currentTarget.value = t.title;
                e.currentTarget.blur();
              }
            }}
            onblur={(e) => rename(t, e.currentTarget.value)}
          />
          {#if due}<DateChip {due} done={isClosed(t)} class="shrink-0" />{/if}
          <span class="flex items-center gap-1 opacity-0 group-focus-within:opacity-100 group-hover:opacity-100 touch:opacity-100">
            <IconButton size="sm" icon={ChevronRight} label="Open subtask" onclick={() => taskUi.open(t.id)} />
            <IconButton size="sm" icon={X} label="Delete subtask" class="touch:hidden" onclick={() => tasks.remove(t.id)} />
          </span>
        </li>
      {/each}
      <li class="flex min-h-row items-center gap-3 rounded-md px-2 focus-within:bg-hover">
        <span class="flex size-4.5 shrink-0 items-center justify-center text-fg-subtle touch:size-5.5" aria-hidden="true">
          <Plus class="size-3.5" strokeWidth={2} />
        </span>
        <input
          bind:value={draft}
          placeholder="Add subtask"
          aria-label="Add subtask"
          enterkeyhint="done"
          class="h-row min-w-0 flex-1 bg-transparent text-base text-fg outline-none placeholder:text-fg-subtle"
          onkeydown={(e) => {
            if (e.key === "Enter" && !e.isComposing) {
              e.preventDefault();
              add();
            }
          }}
        />
      </li>
    </ul>
  </section>
</TaskContextMenu>
