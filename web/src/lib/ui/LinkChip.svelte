<script lang="ts">
import ExternalLink from "@lucide/svelte/icons/external-link";
import { linkHost } from "#lib/domain/quickAdd.ts";
import { cn } from "./cn.ts";

let { url, class: className }: { url: string; class?: string } = $props();

let host = $derived(linkHost(url));
</script>

<!-- A compact link that opens the page in a new tab. -->
<a
  href={url}
  target="_blank"
  rel="noopener noreferrer"
  title={url}
  class={cn(
    "inline-flex h-4.5 max-w-40 items-center gap-1 rounded-xs bg-fill px-1.5 text-xs text-fg-muted transition-colors hover:bg-fill-strong hover:text-fg touch:h-5.5",
    className,
  )}
  onclick={(e) => e.stopPropagation()}
>
  <span class="truncate">{host}</span>
  <ExternalLink class="size-3 shrink-0" strokeWidth={2} />
</a>
