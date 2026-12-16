<script lang="ts">
import { siteIcon } from "#lib/api/links.ts";
import { hostname } from "#lib/domain/links.ts";
import { cn } from "#lib/ui/cn.ts";

// The icon of the site a link is on. Its first letter shows until the icon
// loads, and stays when the site has none.
let { url, class: className }: { url: string; class?: string } = $props();

let state = $state<"loading" | "loaded" | "missing">("loading");
$effect.pre(() => {
  url;
  state = "loading";
});
</script>

<span aria-hidden="true" class={cn("relative grid size-5 shrink-0 place-items-center touch:size-6", className)}>
  {#if state !== "loaded"}
    <span class="grid size-full place-items-center rounded-xs bg-fill text-xs font-semibold text-fg-muted uppercase">{hostname(url).charAt(0)}</span>
  {/if}
  {#if state !== "missing"}
    <img
      src={siteIcon(url)}
      alt=""
      loading="lazy"
      class={cn("size-full rounded-xs object-contain", state === "loading" && "absolute inset-0 opacity-0")}
      onload={() => (state = "loaded")}
      onerror={() => (state = "missing")}
    />
  {/if}
</span>
