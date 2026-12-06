<script lang="ts">
import type { Snippet } from "svelte";
import { cn } from "./cn.ts";

let {
  title,
  subtitle,
  width = "column",
  scrollEl = $bindable(),
  onscroll,
  actions,
  leading,
  footer,
  class: className,
  children,
}: {
  title: string;
  /** Muted text after the title (a count, a date). */
  subtitle?: string;
  /**
   * "column": header and content share the centered reading column.
   * "full": wide content (calendar, gallery, board) fills the pane and the
   * header keeps the same row, with the title at the pane gutter.
   */
  width?: "column" | "full";
  scrollEl?: HTMLElement;
  onscroll?: (e: Event) => void;
  /** Toolbar on the right of the header. */
  actions?: Snippet;
  /** Before the title (a back button on iPhone). */
  leading?: Snippet;
  /** Pinned under the scroll area (a composer). */
  footer?: Snippet;
  class?: string;
  children: Snippet;
} = $props();

const widths = { column: "max-w-column", full: "" };
</script>

<!-- Every route renders inside a Page: one header pattern, one scroll area. -->
<div class="flex h-full min-h-0 flex-col">
  <!-- One rule for every page: a hairline under the header, so it lines up
       with the task detail header and the sidebar edge. -->
  <header class="shrink-0 border-b border-border">
    <div class={cn("mx-auto flex h-13 items-center gap-2 px-gutter touch:h-14", widths[width])}>
      {#if leading}{@render leading()}{/if}
      <h1 class="min-w-0 truncate text-lg font-semibold">{title}</h1>
      {#if subtitle}<span class="shrink-0 text-base tabular-nums text-fg-subtle">{subtitle}</span>{/if}
      {#if actions}<div class="ml-auto flex items-center gap-1">{@render actions()}</div>{/if}
    </div>
  </header>
  <div
    bind:this={scrollEl}
    class="min-h-0 flex-1 overflow-y-auto overscroll-contain"
    {onscroll}
  >
    <div class={cn("mx-auto flex min-h-full w-full flex-col pb-6", widths[width], className)}>
      {@render children()}
    </div>
  </div>
  {#if footer}{@render footer()}{/if}
</div>
