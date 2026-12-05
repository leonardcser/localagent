<script lang="ts">
import type { Snippet } from "svelte";
import { cn } from "./cn.ts";

let {
  selected = false,
  muted = false,
  href,
  onclick,
  oncontextmenu,
  leading,
  meta,
  trailing,
  class: className,
  children,
}: {
  selected?: boolean;
  /** Completed or inactive rows: title in secondary color. */
  muted?: boolean;
  href?: string;
  onclick?: (e: MouseEvent) => void;
  oncontextmenu?: (e: MouseEvent) => void;
  /** Checkbox or icon, vertically centered on the first line. */
  leading?: Snippet;
  /** Secondary line under the title (dates, tags). */
  meta?: Snippet;
  /** Right-aligned content (counts, chevrons, chips). */
  trailing?: Snippet;
  class?: string;
  children: Snippet;
} = $props();

let classes = $derived(
  cn(
    "group relative flex min-h-row w-full items-center gap-3 rounded-md px-2 py-1 text-left",
    "focus-inset has-[button.row-main:focus-visible]:outline-2 has-[button.row-main:focus-visible]:-outline-offset-2 has-[button.row-main:focus-visible]:outline-accent",
    selected ? "bg-selected" : "hover:bg-hover",
    className,
  ),
);
</script>

{#snippet body()}
  <span class={cn("block truncate text-base", muted ? "text-fg-subtle" : "text-fg")}>
    {@render children()}
  </span>
  {#if meta}
    <span class="flex min-w-0 items-center gap-2 text-sm text-fg-subtle">{@render meta()}</span>
  {/if}
{/snippet}

{#snippet content(main: Snippet)}
  {#if leading}<span class="relative z-10 flex shrink-0 items-center">{@render leading()}</span>{/if}
  <span class="flex min-w-0 flex-1 flex-col">{@render main()}</span>
  {#if trailing}
    <span class="relative z-10 flex shrink-0 items-center gap-2 text-sm text-fg-subtle">{@render trailing()}</span>
  {/if}
{/snippet}

<!-- Clickable rows put the click target on the title button and stretch it over
     the row, so leading checkboxes and trailing buttons stay separate controls. -->
{#snippet clickable()}
  <button
    type="button"
    class="row-main min-w-0 text-left outline-none after:absolute after:inset-0 after:content-['']"
    aria-pressed={selected}
    {onclick}
  >
    {@render body()}
  </button>
{/snippet}

{#if href}
  <div role="listitem">
    <a {href} class={classes} aria-current={selected ? "true" : undefined} {oncontextmenu}>
      {@render content(body)}
    </a>
  </div>
{:else if onclick}
  <div role="listitem" class={classes} {oncontextmenu}>{@render content(clickable)}</div>
{:else}
  <div role="listitem" class={classes} {oncontextmenu}>{@render content(body)}</div>
{/if}
