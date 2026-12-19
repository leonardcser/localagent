<script lang="ts">
import type { Snippet } from "svelte";
import { cn } from "./cn.ts";
import { getPageBack } from "./pageBack.ts";

let {
  title,
  subtitle,
  width = "column",
  empty = false,
  flush = false,
  scrollEl = $bindable(),
  onscroll,
  actions,
  leading,
  footer,
  scrollClass,
  class: className,
  children,
}: {
  title: string;
  /** Muted text after the title (a count, a date). */
  subtitle?: string;
  /**
   * Content width under a header that always spans the pane, so switching
   * pages or views never moves it. "column": a reading column from the left
   * gutter (lists, chat, settings). "full": the whole pane (calendar,
   * gallery, board).
   */
  width?: "column" | "full";
  /**
   * The content is an empty state: the column spans the pane so the state
   * centers in it, the same on every page. Controls that keep the reading
   * width (an add field) wrap themselves in `max-w-column`.
   */
  empty?: boolean;
  /** Content starts at the header line (the calendar grid). */
  flush?: boolean;
  scrollEl?: HTMLElement;
  onscroll?: (e: Event) => void;
  /** Toolbar on the right of the header. */
  actions?: Snippet;
  /** Before the title (a project's picture). */
  leading?: Snippet;
  /** Pinned under the scroll area (a composer). */
  footer?: Snippet;
  /** Extra classes for the scroll area around the content. */
  scrollClass?: string;
  class?: string;
  children: Snippet;
} = $props();

const Back = getPageBack();
const widths = { column: "max-w-column", full: "" };
</script>

<!-- Every route renders inside a Page: one header pattern, one scroll area. -->
<div class="flex h-full min-h-0 flex-col">
  <!-- One rule for every page: a hairline under the header, so it lines up
       with the task detail header and the sidebar edge. -->
  <header class="shrink-0 border-b border-border">
    <div class="flex h-13 items-center gap-2 px-gutter touch:h-14">
      <Back />
      {#if leading}{@render leading()}{/if}
      <div class="flex min-w-0 items-baseline gap-2">
        <h1 class="max-w-full shrink-0 truncate text-lg font-semibold">{title}</h1>
        {#if subtitle}<span class="min-w-0 truncate text-base tabular-nums text-fg-subtle">{subtitle}</span>{/if}
      </div>
      {#if actions}<div class="ml-auto flex items-center gap-1">{@render actions()}</div>{/if}
    </div>
  </header>
  <div
    bind:this={scrollEl}
    class={cn("min-h-0 flex-1 overflow-y-auto overscroll-contain", scrollClass)}
    {onscroll}
  >
    <!-- Page blocks (an add row, groups, a grid) stack with one gap, the same
         as the space under the header. -->
    <div class={cn("flex min-h-full w-full flex-col gap-section pb-6", !flush && "pt-section", widths[empty ? "full" : width], className)}>
      {@render children()}
    </div>
  </div>
  {#if footer}{@render footer()}{/if}
</div>
