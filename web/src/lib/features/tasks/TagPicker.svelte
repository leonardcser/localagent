<script lang="ts">
import Plus from "@lucide/svelte/icons/plus";
import Search from "@lucide/svelte/icons/search";
import { SEPARATOR } from "#lib/domain/tags.ts";
import { tags } from "#lib/stores/tags.svelte.ts";
import Input from "#lib/ui/Input.svelte";
import OptionItem from "#lib/ui/OptionItem.svelte";

let {
  selected,
  ontoggle,
}: {
  /** Ids of the tags on the task(s). */
  selected: string[];
  /** A tag id to add or remove; a new tag is created first. */
  ontoggle: (tagId: string) => void;
} = $props();

let query = $state("");
let input = $state<HTMLInputElement>();
let active = $state(0);

$effect(() => {
  input?.focus();
});

let typed = $derived(query.trim().replace(/^#/, "").replaceAll("/", SEPARATOR));
let all = $derived(
  tags.all
    .map((t) => ({ id: t.id, path: tags.path(t.id) }))
    .sort((a, b) => a.path.localeCompare(b.path)),
);
let options = $derived.by(() => {
  const q = typed.toLowerCase();
  const list = all.filter((t) => !q || t.path.toLowerCase().includes(q));
  // Tags on the task first, then the rest alphabetically.
  return [
    ...list.filter((t) => selected.includes(t.id)),
    ...list.filter((t) => !selected.includes(t.id)),
  ];
});
let canCreate = $derived(!!typed && !tags.find(typed));
let count = $derived(options.length + (canCreate ? 1 : 0));

function choose(i: number) {
  if (canCreate && i === options.length) ontoggle(tags.ensure([typed])[0]);
  else if (options[i]) ontoggle(options[i].id);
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
    {#each options as tag, i (tag.id)}
      <OptionItem
        label={tag.path.replaceAll(SEPARATOR, " / ")}
        checked={selected.includes(tag.id)}
        class={i === active ? "bg-selected" : ""}
        onclick={() => choose(i)}
      />
    {/each}
    {#if canCreate}
      <OptionItem
        icon={Plus}
        label={`Create "${typed.replaceAll(SEPARATOR, " / ")}"`}
        class={active === options.length ? "bg-selected" : ""}
        onclick={() => choose(options.length)}
      />
    {/if}
    {#if !count}<p class="px-2 py-1.5 text-sm text-fg-subtle">Type to create a tag.</p>{/if}
  </div>
</div>
