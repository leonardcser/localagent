<script lang="ts">
import type { Snippet } from "svelte";
import { cn } from "./cn.ts";

let {
  header,
  footer,
  class: className,
  children,
}: {
  /** The header row: a title, a toolbar, a close button. */
  header: Snippet;
  /** The action bar under the body: the form's buttons. */
  footer?: Snippet;
  /** Extra classes for the scrolling body. */
  class?: string;
  children: Snippet;
} = $props();
</script>

<!-- The one panel layout: a header bar, a scrolling body, an optional
     footer bar. Detail drawers, sheets and dialogs all use it. Beside a page,
     its header hairline lines up with the page header next to it. The last
     bar clears the iPhone's home indicator. -->
<div class="flex h-full min-h-0 flex-col">
  <header class="box-content flex h-13 shrink-0 items-center gap-2 border-b border-border px-4 touch:h-14">
    {@render header()}
  </header>
  <div
    class={cn(
      "min-h-0 flex-1 overflow-y-auto overscroll-contain px-4 pt-4",
      footer ? "pb-4" : "pb-[calc(--spacing(6)+env(safe-area-inset-bottom,0px))]",
      className,
    )}
  >
    {@render children()}
  </div>
  {#if footer}
    <footer
      class="flex shrink-0 items-center justify-end gap-2 border-t border-border px-4 pt-3 pb-[max(--spacing(3),env(safe-area-inset-bottom,0px))] touch:*:flex-1"
    >
      {@render footer()}
    </footer>
  {/if}
</div>
