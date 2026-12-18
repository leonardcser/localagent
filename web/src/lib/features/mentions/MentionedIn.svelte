<script lang="ts">
import { type Ref, refKey } from "#lib/domain/mentions.ts";
import { mentions } from "#lib/stores/mentions.svelte.ts";
import { cn } from "#lib/ui/cn.ts";
import MentionChip from "./MentionChip.svelte";

// The tasks, notes and projects that mention an item; nothing when none do.
let { of, class: className }: { of: Ref; class?: string } = $props();

let sources = $derived(mentions.of(of));
</script>

{#if sources.length}
  <div class={cn("flex min-w-0 flex-wrap items-center gap-1.5 text-sm text-fg-subtle", className)}>
    <span>Mentioned in</span>
    {#each sources as ref (refKey(ref))}<MentionChip {ref} />{/each}
  </div>
{/if}
