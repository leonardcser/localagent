<script lang="ts">
import Plus from "@lucide/svelte/icons/plus";
import Search from "@lucide/svelte/icons/search";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Input from "#lib/ui/Input.svelte";
import OptionItem from "#lib/ui/OptionItem.svelte";

let {
  selected,
  ontoggle,
}: {
  /** Tags currently on the task(s). */
  selected: string[];
  ontoggle: (tag: string) => void;
} = $props();

let query = $state("");
let input = $state<HTMLInputElement>();
let active = $state(0);

$effect(() => {
  input?.focus();
});

let typed = $derived(query.trim().replace(/^#/, "").replaceAll("/", "::"));
let options = $derived.by(() => {
  const q = typed.toLowerCase();
  const list = tasks.allTags.filter((t) => !q || t.toLowerCase().includes(q));
  // Tags on the task first, then the rest alphabetically.
  return [
    ...list.filter((t) => selected.includes(t)),
    ...list.filter((t) => !selected.includes(t)),
  ];
});
let canCreate = $derived(
  !!typed &&
    !tasks.allTags.some((t) => t.toLowerCase() === typed.toLowerCase()),
);
let count = $derived(options.length + (canCreate ? 1 : 0));

function choose(i: number) {
  if (canCreate && i === options.length) ontoggle(typed);
  else if (options[i]) ontoggle(options[i]);
  query = "";
  active = 0;
}

function onkeydown(e: KeyboardEvent) {
  if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    e.preventDefault();
    const step = e.key === "ArrowDown" ? 1 : -1;
    active = (active + step + count) % Math.max(count, 1);
  } else if (e.key === "Enter") {
    e.preventDefault();
    if (count) choose(Math.min(active, count - 1));
  }
}
</script>

<div class="flex w-64 flex-col gap-1">
  <Input
    bind:ref={input}
    bind:value={query}
    icon={Search}
    size="sm"
    placeholder="Find or create a tag"
    aria-label="Find or create a tag"
    oninput={() => (active = 0)}
    {onkeydown}
  />
  <div class="flex max-h-64 flex-col overflow-y-auto overscroll-contain pt-1" role="menu">
    {#each options as tag, i (tag)}
      <OptionItem
        label={tag.replaceAll("::", " / ")}
        checked={selected.includes(tag)}
        class={i === active ? "bg-selected" : ""}
        onclick={() => choose(i)}
      />
    {/each}
    {#if canCreate}
      <OptionItem
        icon={Plus}
        label={`Create "${typed.replaceAll("::", " / ")}"`}
        class={active === options.length ? "bg-selected" : ""}
        onclick={() => choose(options.length)}
      />
    {/if}
    {#if !count}<p class="px-2 py-1.5 text-sm text-fg-subtle">Type to create a tag.</p>{/if}
  </div>
</div>
