<script lang="ts">
import ChevronLeft from "@lucide/svelte/icons/chevron-left";
import { page } from "$app/state";
import { cn } from "#lib/ui/cn.ts";
import { parentOf } from "./nav.ts";

// Leads to the page above this one. More only exists on phones: elsewhere the
// sidebar is always there.
let parent = $derived(parentOf(page.url.pathname));

/**
 * Coming from the parent, this goes back in the history, which keeps its
 * scroll position and the phone's back swipe in step.
 */
function onclick(e: MouseEvent) {
  if (e.metaKey || e.ctrlKey || e.shiftKey || !("navigation" in window)) return;
  const { currentEntry } = navigation;
  const before = navigation.entries()[(currentEntry?.index ?? 0) - 1]?.url;
  if (!before || new URL(before).pathname !== parent?.href) return;
  e.preventDefault();
  history.back();
}
</script>

{#if parent}
  <a href={parent.href} {onclick} aria-label="Back to {parent.label}"
    class={cn("-mr-1.5 -ml-3 grid size-10 shrink-0 place-items-center rounded-md text-fg-muted transition-colors hover:bg-hover hover:text-fg active:bg-fill", parent.href === "/more" && "md:hidden")}>
    <ChevronLeft class="size-6" strokeWidth={2} />
  </a>
{/if}
