<script lang="ts">
import type { Snippet } from "svelte";
import ActionItems from "./ActionItems.svelte";
import ActionsButton from "./ActionsButton.svelte";
import ContextMenu from "./ContextMenu.svelte";
import { mouse } from "./mouse.ts";
import type { RowAction } from "./types.ts";

let {
  name,
  subtitle,
  leading,
  panel,
  actions,
  children,
}: {
  /** What the row is: the sheet's title and the options button's label. */
  name: string;
  subtitle?: string;
  /** The sheet's badge. */
  leading?: Snippet;
  /** Shown above the actions in the sheet. */
  panel?: Snippet;
  /** Danger actions go last, after a separator. */
  actions: RowAction[];
  children: Snippet;
} = $props();
</script>

{#snippet menu()}<ActionItems {actions} />{/snippet}
{#snippet button()}<ActionsButton {name} {subtitle} {leading} {panel} {actions} />{/snippet}

<!-- A row's actions: right click or a hover button on desktop, a sheet on touch screens. -->
{#if mouse.current}
  <div class="relative grid min-w-0">
    <ContextMenu {menu}>{@render children()}</ContextMenu>
    <!-- Floats beside the ring on hover, so it takes no room and rings line up. -->
    <div class="absolute top-1/2 right-12 -translate-y-1/2 rounded-md bg-hover opacity-0 transition-opacity group-hover/row:opacity-100 focus-within:opacity-100 has-data-[state=open]:opacity-100">
      {@render button()}
    </div>
  </div>
{:else}
  <div class="grid min-w-0 grid-cols-[minmax(0,1fr)_auto] items-center gap-1">
    {@render children()}
    {@render button()}
  </div>
{/if}
