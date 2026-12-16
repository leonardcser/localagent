<script lang="ts">
import { cn } from "#lib/ui/cn.ts";
import { renderMarkdown, renderMarkdownSync } from "./markdown.ts";

let { source, class: className }: { source: string; class?: string } = $props();

// Plain text renders synchronously (no flash); code waits for Shiki.
let html = $state("");
$effect(() => {
  const sync = renderMarkdownSync(source);
  if (sync !== null) {
    html = sync;
    return;
  }
  let stale = false;
  renderMarkdown(source).then((h) => {
    if (!stale) html = h;
  });
  return () => {
    stale = true;
  };
});

function onclick(e: MouseEvent) {
  const btn = (e.target as HTMLElement).closest<HTMLButtonElement>(".copy-btn");
  if (!btn?.dataset.code) return;
  void navigator.clipboard.writeText(btn.dataset.code);
  btn.dataset.copied = "";
  setTimeout(() => delete btn.dataset.copied, 1200);
}
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class={cn("prose", className)} {onclick}>
  {#if html}{@html html}{:else}<p class="whitespace-pre-wrap">{source}</p>{/if}
</div>
