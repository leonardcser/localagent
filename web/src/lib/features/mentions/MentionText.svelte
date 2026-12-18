<script lang="ts">
import { segments } from "#lib/domain/mentions.ts";
import { cn } from "#lib/ui/cn.ts";
import MentionChip from "./MentionChip.svelte";

// Written text with its mentions as chips; a click beside them edits it.
let {
  text,
  onedit,
  class: className,
}: { text: string; onedit: () => void; class?: string } = $props();
</script>

<!-- The Edit button serves the keyboard and screen readers: its click bubbles. -->
<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class={cn("relative cursor-text whitespace-pre-wrap [overflow-wrap:anywhere]", className)}
  onclick={onedit}
>{#each segments(text) as s, i (i)}{#if "ref" in s}<MentionChip ref={s.ref} label={s.label} />{:else}{s.text}{/if}{/each}<button type="button" class="sr-only rounded-sm bg-raised text-sm text-fg shadow-float focus-visible:not-sr-only focus-visible:absolute focus-visible:top-0 focus-visible:right-0 focus-visible:px-1.5">Edit</button></div>
