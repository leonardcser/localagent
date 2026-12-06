<script lang="ts">
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import Plus from "@lucide/svelte/icons/plus";
import X from "@lucide/svelte/icons/x";
import type { Task } from "#lib/api/types.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Checkbox from "#lib/ui/Checkbox.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import { toggleDone } from "./actions.ts";
import { taskUi } from "./taskUi.svelte.ts";

let { parent }: { parent: Task } = $props();

let list = $derived(tasks.subtasksOf(parent.id));
let done = $derived(list.filter((t) => t.status === "done").length);
let draft = $state("");

function add() {
  const title = draft.trim();
  if (!title) return;
  void tasks.add({ title, parentId: parent.id, tags: parent.tags });
  draft = "";
}

function rename(t: Task, title: string) {
  const next = title.trim();
  if (next && next !== t.title) void tasks.update(t.id, { title: next });
}
</script>

<!-- A checklist inside the task. Subtasks are tasks, so each can open on its own. -->
<section aria-label="Subtasks">
  <h3 class="flex h-ctl-sm items-center gap-2 text-sm font-medium text-fg-muted">
    Subtasks
    {#if list.length}<span class="tabular-nums text-fg-subtle">{done}/{list.length}</span>{/if}
  </h3>
  <ul class="-mx-2 flex flex-col">
    {#each list as t (t.id)}
      <li class="group flex min-h-row items-center gap-3 rounded-md px-2 hover:bg-hover">
        <Checkbox
          checked={t.status === "done"}
          progress={t.status === "doing"}
          label={t.status === "done" ? `Reopen ${t.title}` : `Complete ${t.title}`}
          onchange={() => toggleDone([t.id])}
        />
        <input
          value={t.title}
          aria-label="Subtask title"
          class="h-row min-w-0 flex-1 text-ellipsis bg-transparent text-base outline-none {t.status === 'done' ? 'text-fg-subtle' : 'text-fg'}"
          onkeydown={(e) => {
            if (e.key === "Enter") e.currentTarget.blur();
            if (e.key === "Escape") {
              e.currentTarget.value = t.title;
              e.currentTarget.blur();
            }
          }}
          onblur={(e) => rename(t, e.currentTarget.value)}
        />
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
