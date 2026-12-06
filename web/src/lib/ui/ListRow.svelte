<script lang="ts">
import type { Snippet } from "svelte";
import type { HTMLAttributes } from "svelte/elements";
import { cn } from "./cn.ts";

let {
  selected = false,
  muted = false,
  href,
  external = false,
  onclick,
  oncontextmenu,
  leading,
  meta,
  trailing,
  metaInline = false,
  class: className,
  children,
  ...rest
}: Omit<HTMLAttributes<HTMLDivElement>, "onclick" | "oncontextmenu"> & {
  selected?: boolean;
  /** Completed or inactive rows: title in secondary color. */
  muted?: boolean;
  href?: string;
  /** Open `href` in a new tab, without referrer. */
  external?: boolean;
  onclick?: (e: MouseEvent) => void;
  oncontextmenu?: (e: MouseEvent) => void;
  /** Checkbox or icon, vertically centered on the first line. */
  leading?: Snippet;
  /** Secondary line under the title (dates, tags). */
  meta?: Snippet;
  /** Right-aligned content (counts, chevrons, chips). */
  trailing?: Snippet;
  /** Wide screens show the meta after the title on one line. */
  metaInline?: boolean;
  class?: string;
  children: Snippet;
} = $props();

const passThrough =
  "pointer-events-none relative z-10 [&_:is(a,button,input,[role=checkbox])]:pointer-events-auto";

let classes = $derived(
  cn(
    "group relative flex min-h-row w-full items-center gap-3 rounded-md px-2 py-1 text-left",
    "focus-inset has-[.row-main:focus-visible]:outline-2 has-[.row-main:focus-visible]:-outline-offset-2 has-[.row-main:focus-visible]:outline-accent",
    selected ? "bg-selected" : "hover:bg-hover",
    className,
  ),
);
</script>

{#snippet body()}
  <span class={cn("block truncate text-base", muted ? "text-fg-subtle" : "text-fg", metaInline && "md:min-w-0 md:shrink")}>
    {@render children()}
  </span>
  {#if meta}
    <span class={cn("flex min-w-0 items-center gap-2 overflow-hidden text-sm text-fg-subtle", metaInline && "md:shrink-[2]")}>{@render meta()}</span>
  {/if}
{/snippet}

<!-- Side content lets clicks through to the row, except its own controls. -->
{#snippet content(main: Snippet)}
  {#if leading}<span class={cn("flex shrink-0 items-center", passThrough)}>{@render leading()}</span>{/if}
  <span class={cn("flex min-w-0 flex-1 flex-col", metaInline && "md:flex-row md:items-center md:gap-2")}>{@render main()}</span>
  {#if trailing}
    <span class={cn("flex shrink-0 items-center gap-2 text-sm text-fg-subtle", passThrough)}>{@render trailing()}</span>
  {/if}
{/snippet}

<!-- Clickable rows put the click target (a link or a button) on the title and
     stretch it over the row, so leading checkboxes and trailing buttons stay
     separate controls instead of nesting inside it. -->
{#snippet link()}
  <a
    {href}
    class={cn("row-main min-w-0 outline-none after:absolute after:inset-0 after:content-['']", metaInline && "md:flex md:items-center md:gap-2")}
    aria-current={selected ? "true" : undefined}
    target={external ? "_blank" : undefined}
    rel={external ? "noopener noreferrer" : undefined}
    {onclick}
  >
    {@render body()}
  </a>
{/snippet}

{#snippet button()}
  <button
    type="button"
    class={cn("row-main min-w-0 text-left outline-none after:absolute after:inset-0 after:content-['']", metaInline && "md:flex md:items-center md:gap-2")}
    aria-pressed={selected}
    {onclick}
  >
    {@render body()}
  </button>
{/snippet}

<div role="listitem" {...rest} class={classes} {oncontextmenu}>
  {@render content(href ? link : onclick ? button : body)}
</div>
