<script lang="ts">
import type { Snippet } from "svelte";
import TaskMenu from "#lib/features/tasks/TaskMenu.svelte";
import { taskUi } from "#lib/features/tasks/taskUi.svelte.ts";
import ContextMenu from "#lib/ui/ContextMenu.svelte";
import { calendar } from "./calendar.svelte.ts";
import EntryMenu from "./EntryMenu.svelte";
import { type CalendarItem, key } from "./items.ts";

let {
  items,
  children,
}: {
  items: CalendarItem[];
  /** A grid whose items are marked with `data-item`, their key. */
  children: Snippet;
} = $props();

let open = $state(false);
let item = $state.raw<CalendarItem>();

// A long press drags an item, so a touch never opens the menu.
function onpointerdown(e: PointerEvent) {
  if (e.pointerType !== "mouse") item = undefined;
}

// Off an item the browser shows its own menu.
function oncontextmenu(e: MouseEvent) {
  const touch = e instanceof PointerEvent && e.pointerType === "touch";
  const id = (e.target as HTMLElement).closest<HTMLElement>("[data-item]")
    ?.dataset.item;
  item = touch ? undefined : items.find((i) => key(i) === id);
  if (!item) e.stopPropagation();
}

function onOpenChange(o: boolean) {
  if (!o) return;
  if (!item) open = false;
  else if (item.kind === "task") {
    // The menu acts on this task alone, and its detail replaces the editor.
    taskUi.clear();
    calendar.close();
  }
}
</script>

<ContextMenu bind:open {onOpenChange}>
  {#snippet menu()}
    {#if item?.kind === "task"}
      <TaskMenu task={item.task} close={() => (open = false)} />
    {:else if item}
      <EntryMenu {item} />
    {/if}
  {/snippet}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="contents" {onpointerdown} {oncontextmenu}>{@render children()}</div>
</ContextMenu>
