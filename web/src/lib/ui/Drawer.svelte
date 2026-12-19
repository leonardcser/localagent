<script lang="ts">
import type { Snippet } from "svelte";
import { MediaQuery } from "svelte/reactivity";
import { cn } from "./cn.ts";
import Dialog from "./Dialog.svelte";

let {
  open,
  title,
  overlay = false,
  modal = false,
  fill = false,
  onclose,
  children,
}: {
  open: boolean;
  /** Names the drawer for screen readers. */
  title: string;
  /**
   * On wide screens, float over the page under its header rather than dock
   * beside it, so a page that fills the pane keeps its width.
   */
  overlay?: boolean;
  /** A dialog on every screen, for a page that is covered, such as by a call. */
  modal?: boolean;
  /** On narrow screens, take the full height whatever the content. */
  fill?: boolean;
  onclose: () => void;
  /** A Pane; gets whether it renders in a sheet. */
  children: Snippet<[sheet: boolean]>;
} = $props();

const wide = new MediaQuery("min-width: 56.25rem");
</script>

<!-- A detail panel: beside or over the page on wide screens, a bottom sheet
     on narrow ones. -->
{#if wide.current && !modal}
  {#if open}
    <aside
      aria-label={title}
      class={cn(
        "flex w-drawer shrink-0 flex-col border-l border-border bg-bg",
        overlay &&
          "absolute right-0 bottom-0 top-[calc(--spacing(13)+1px)] z-20 shadow-drawer animate-[drawer-in_200ms_var(--ease-out)] touch:top-[calc(--spacing(14)+1px)]",
      )}
    >
      {@render children(false)}
    </aside>
  {/if}
{:else}
  <Dialog bind:open={() => open, (v) => !v && onclose()} {title} {fill} bare>
    {#if open}{@render children(true)}{/if}
  </Dialog>
{/if}
