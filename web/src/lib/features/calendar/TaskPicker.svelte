<script lang="ts">
import Plus from "@lucide/svelte/icons/plus";
import Search from "@lucide/svelte/icons/search";
import type { Task } from "#lib/api/types.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import { cn } from "#lib/ui/cn.ts";
import Input from "#lib/ui/Input.svelte";

let {
  query = $bindable(""),
  ref = $bindable(),
  onpick,
  oncreate,
}: {
  query?: string;
  ref?: HTMLInputElement;
  onpick: (task: Task) => void;
  /** Enter on a title that matches no task creates one. */
  oncreate: (title: string) => void;
} = $props();

let active = $state(0);

let matches = $derived.by(() => {
  const q = query.trim().toLowerCase();
  const open = tasks.all.filter((t) => t.status !== "done");
  const found = q
    ? open.filter((t) => t.title.toLowerCase().includes(q))
    : open;
  return found
    .sort((a, b) => {
      if (q) {
        const pa = a.title.toLowerCase().startsWith(q) ? 0 : 1;
        const pb = b.title.toLowerCase().startsWith(q) ? 0 : 1;
        if (pa !== pb) return pa - pb;
      }
      return b.updatedAtMs - a.updatedAtMs;
    })
    .slice(0, 6);
});

let exact = $derived(
  matches.some((t) => t.title.toLowerCase() === query.trim().toLowerCase()),
);
let canCreate = $derived(query.trim() !== "" && !exact);
let count = $derived(matches.length + (canCreate ? 1 : 0));

$effect(() => {
  void query;
  active = 0;
});

function choose(i: number) {
  if (i < matches.length) onpick(matches[i]);
  else if (canCreate) oncreate(query.trim());
}

function onkeydown(e: KeyboardEvent) {
  if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    e.preventDefault();
    if (!count) return;
    active = (active + (e.key === "ArrowDown" ? 1 : -1) + count) % count;
  } else if (e.key === "Enter") {
    e.preventDefault();
    if (count) choose(active);
  }
}
</script>

<div class="flex flex-col gap-1">
  <Input
    bind:value={query}
    bind:ref
    icon={Search}
    placeholder="Find or create a task"
    aria-label="Task"
    role="combobox"
    aria-expanded={count > 0}
    aria-controls="task-picker-list"
    autocomplete="off"
    {onkeydown}
  />
  {#if count > 0}
    <div id="task-picker-list" role="listbox" class="flex flex-col">
      {#each matches as task, i (task.id)}
        <button
          type="button"
          role="option"
          aria-selected={i === active}
          class={cn(
            "flex h-ctl-sm min-w-0 items-center rounded-sm px-2.5 text-left text-base touch:h-ctl-md",
            i === active ? "bg-selected text-fg" : "text-fg-muted hover:bg-hover",
          )}
          onpointerenter={() => (active = i)}
          onclick={() => choose(i)}
        >
          <span class="truncate">{task.title}</span>
        </button>
      {/each}
      {#if canCreate}
        <button
          type="button"
          role="option"
          aria-selected={active === matches.length}
          class={cn(
            "flex h-ctl-sm min-w-0 items-center gap-1.5 rounded-sm px-2.5 text-left text-base touch:h-ctl-md",
            active === matches.length ? "bg-selected text-fg" : "text-fg-muted hover:bg-hover",
          )}
          onpointerenter={() => (active = matches.length)}
          onclick={() => choose(matches.length)}
        >
          <Plus class="size-icon shrink-0" strokeWidth={1.75} />
          <span class="truncate">New task “{query.trim()}”</span>
        </button>
      {/if}
    </div>
  {/if}
</div>
