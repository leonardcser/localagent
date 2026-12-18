<script lang="ts">
import Circle from "@lucide/svelte/icons/circle";
import CircleCheck from "@lucide/svelte/icons/circle-check";
import StickyNote from "@lucide/svelte/icons/sticky-note";
import { noteTitle, type Ref } from "#lib/domain/mentions.ts";
import { isOpen } from "#lib/domain/taskQuery.ts";
import ProjectMark from "#lib/features/projects/ProjectMark.svelte";
import { mentions } from "#lib/stores/mentions.svelte.ts";
import { cn } from "#lib/ui/cn.ts";
import { openMention } from "./open.ts";

// A mentioned task, note or project under its current title. One that is
// gone keeps the label it was mentioned with, struck through.
let { ref, label = "" }: { ref: Ref; label?: string } = $props();

let target = $derived(mentions.resolve(ref));
let title = $derived(
  !target
    ? label
    : target.kind === "note"
      ? noteTitle(target.item)
      : target.item.title,
);
let closed = $derived(target?.kind === "task" && !isOpen(target.item));
let gone = $derived(!target && mentions.loaded);
</script>

<button
  type="button"
  disabled={!target}
  title={gone ? "Deleted" : undefined}
  class={cn(
    "inline-flex max-w-full items-center gap-1 rounded-sm bg-fill px-1.5 py-px align-baseline text-sm text-fg transition-colors hover:bg-fill-strong",
    closed && "text-fg-muted",
    gone && "text-fg-subtle line-through",
  )}
  onclick={(e) => {
    e.stopPropagation();
    openMention(ref);
  }}
>
  {#if target?.kind === "project"}
    <ProjectMark project={target.item} class="size-3.5" />
  {:else if ref.kind === "note"}
    <StickyNote class="size-3.5 shrink-0 text-fg-subtle" strokeWidth={1.75} aria-hidden="true" />
  {:else if closed}
    <CircleCheck class="size-3.5 shrink-0 text-fg-subtle" strokeWidth={1.75} aria-hidden="true" />
  {:else}
    <Circle class="size-3.5 shrink-0 text-fg-subtle" strokeWidth={1.75} aria-hidden="true" />
  {/if}
  <span class="min-w-0 self-baseline truncate">{title || "Untitled"}</span>
</button>
