<script lang="ts">
import Plus from "@lucide/svelte/icons/plus";
import Search from "@lucide/svelte/icons/search";
import { lookColor, lookIcon } from "#lib/features/icons/icons.ts";
import { blockOwner, matchingOwners, type Owner } from "./items.ts";
import { habits } from "#lib/stores/habits.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import { cn } from "#lib/ui/cn.ts";
import Input from "#lib/ui/Input.svelte";

let {
  query = $bindable(""),
  ref = $bindable(),
  onpick,
  oncreate,
  creating = false,
}: {
  query?: string;
  ref?: HTMLInputElement;
  creating?: boolean;
  onpick: (owner: Owner, title: string) => void;
  /** Enter on a title that matches no task creates one. */
  oncreate: (title: string) => void;
} = $props();

let active = $state(0);

let matches = $derived(matchingOwners(tasks.all, habits.all, query));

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
  const match = matches[i];
  if (match) onpick(blockOwner(match), match.title);
  else if (canCreate) oncreate(query.trim());
}

function onkeydown(e: KeyboardEvent) {
  if (e.isComposing) return;
  if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    e.preventDefault();
    if (!count) return;
    active = (active + (e.key === "ArrowDown" ? 1 : -1) + count) % count;
    document
      .getElementById("task-picker-list")
      ?.children[active]?.scrollIntoView({ block: "nearest" });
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
    placeholder="Find a task or habit"
    aria-label="Task or habit"
    role="combobox"
    aria-expanded={count > 0}
    aria-controls={count ? 'task-picker-list' : undefined}
    aria-activedescendant={count ? `owner-${active}` : undefined}
    autocomplete="off"
    {onkeydown}
  />
  {#if count > 0}
    <div id="task-picker-list" role="listbox" class="flex max-h-40 flex-col overflow-y-auto [&>button]:shrink-0">
      {#each matches as item, i (item.id)}
        <button
          type="button"
          role="option"
          tabindex="-1"
          id="owner-{i}"
          aria-selected={i === active}
          class={cn(
            "flex h-ctl-sm min-w-0 items-center rounded-sm px-2.5 text-left text-base touch:h-ctl-md",
            i === active ? "bg-selected text-fg" : "text-fg-muted hover:bg-hover",
          )}
          onpointerenter={() => (active = i)}
          onclick={() => choose(i)}
        >
          {#if "icon" in item}
            {@const Icon = lookIcon(item.icon)}
            <Icon class="mr-1.5 size-4 shrink-0" color={lookColor(item)} />
          {/if}
          <span class="truncate">{item.title}</span>
          {#if "icon" in item}<span class="ml-auto pl-2 text-sm text-fg-muted">Habit</span>{/if}
        </button>
      {/each}
      {#if canCreate}
        <button
          type="button"
          role="option"
          tabindex="-1"
          id="owner-{matches.length}"
          aria-selected={active === matches.length}
          class={cn(
            "flex h-ctl-sm min-w-0 items-center gap-1.5 rounded-sm px-2.5 text-left text-base touch:h-ctl-md",
            active === matches.length ? "bg-selected text-fg" : "text-fg-muted hover:bg-hover",
          )}
          onpointerenter={() => (active = matches.length)}
          onclick={() => choose(matches.length)}
        >
          <Plus class="size-icon shrink-0" strokeWidth={1.75} />
          <span class="truncate">{creating ? 'New task + block' : 'New task'} “{query.trim()}”</span>
        </button>
      {/if}
    </div>
  {/if}
</div>
