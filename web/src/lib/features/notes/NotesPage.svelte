<script lang="ts">
import StickyNote from "@lucide/svelte/icons/sticky-note";
import { onMount, tick } from "svelte";
import { page } from "$app/state";
import { provideNewItem } from "#lib/features/shell/shortcuts.svelte.ts";
import { notes } from "#lib/stores/notes.svelte.ts";
import { projects } from "#lib/stores/projects.svelte.ts";
import EmptyState from "#lib/ui/EmptyState.svelte";
import Page from "#lib/ui/Page.svelte";
import Select from "#lib/ui/Select.svelte";
import Skeleton from "#lib/ui/Skeleton.svelte";
import NoteComposer from "./NoteComposer.svelte";
import NoteList from "./NoteList.svelte";

/** Which notes show: all, those without a project ("none"), or a project's. */
let filter = $state("");
let composer = $state<HTMLTextAreaElement>();

let shown = $derived(
  filter === ""
    ? notes.list
    : (notes.byProject.get(filter === "none" ? "" : filter) ?? []),
);
/** Projects with notes, and the active ones notes can go to. */
let options = $derived(
  projects.list.filter(
    (p) => p.status === "active" || notes.byProject.has(p.id),
  ),
);
let target = $derived(filter && filter !== "none" ? filter : undefined);

// A note opened from a mention scrolls into view and flashes.
$effect(() => {
  const id = page.url.hash.slice(1);
  if (!notes.loaded || !id) return;
  filter = "";
  void tick().then(() => {
    const row = document.getElementById(id);
    row?.scrollIntoView({ block: "center" });
    row?.animate(
      [{ background: "var(--color-selected)" }, { background: "transparent" }],
      { duration: 1600, easing: "ease-out" },
    );
  });
});

onMount(() => {
  return provideNewItem("New note", () => composer?.focus());
});
</script>

<Page title="Notes" subtitle={notes.loaded && shown.length ? String(shown.length) : undefined} empty={notes.loaded && !shown.length}>
  {#snippet actions()}
    {#if options.length}
      <Select size="sm" aria-label="Show notes of" class="w-40" bind:value={filter}>
        <option value="">All notes</option>
        <option value="none">Without a project</option>
        {#each options as p (p.id)}<option value={p.id}>{p.title}</option>{/each}
      </Select>
    {/if}
  {/snippet}

  <div class="max-w-column"><NoteComposer bind:ref={composer} projectId={target} placeholder="Write down a thought or an idea" /></div>
  {#if !notes.loaded}
    <div class="flex flex-col gap-2 px-gutter">
      {#each [0, 1, 2] as i (i)}<Skeleton class="h-6 w-2/3" />{/each}
    </div>
  {:else if !shown.length}
    <EmptyState icon={StickyNote} title="No notes yet" description="Thoughts and ideas, on a project or on their own. Turn one into a task when it's time to act." />
  {:else}
    <NoteList list={shown} label="Notes" hideProject={!!target} />
  {/if}
</Page>
