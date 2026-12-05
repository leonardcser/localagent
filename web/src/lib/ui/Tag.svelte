<script lang="ts">
import { tagPath } from "#lib/domain/tags.ts";
import { cn } from "./cn.ts";

let {
  tag,
  href,
  class: className,
}: {
  /** Raw tag; `a::b::c` renders as "a / b / c" with a muted parent path. */
  tag: string;
  href?: string;
  class?: string;
} = $props();

let parts = $derived(tagPath(tag));
let classes = $derived(
  cn(
    "inline-flex h-4.5 max-w-48 items-center truncate rounded-xs bg-fill px-1.5 text-xs text-fg-muted touch:h-5.5",
    href && "hover:bg-fill-strong hover:text-fg",
    className,
  ),
);
</script>

{#snippet label()}
  {#if parts.length > 1}<span class="text-fg-subtle">{parts.slice(0, -1).join(" / ")}&nbsp;/&nbsp;</span>{/if}{parts[parts.length - 1]}
{/snippet}

{#if href}
  <a {href} class={classes}>{@render label()}</a>
{:else}
  <span class={classes}>{@render label()}</span>
{/if}
