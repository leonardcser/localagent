<script lang="ts">
import type { Snippet } from "svelte";
import type { Task } from "#lib/api/types.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import ContextMenu from "#lib/ui/ContextMenu.svelte";
import TaskMenu from "./TaskMenu.svelte";

let {
  onopen,
  children,
}: {
  /** The task under the pointer, as its menu opens. */
  onopen?: (task: Task) => void;
  /** Rows marked with `data-task-id`. */
  children: Snippet;
} = $props();

let open = $state(false);
let task = $state<Task | null>(null);

const field = (el: HTMLElement) => el.matches("input, textarea");

function taskAt(el: HTMLElement): Task | null {
  const id = el.closest<HTMLElement>("[data-task-id]")?.dataset.taskId;
  return (id && tasks.byId.get(id)) || null;
}

// A long press opens the menu on a timer, without a contextmenu event on iOS,
// so a touch picks the row as it lands.
function onpointerdown(e: PointerEvent) {
  if (e.pointerType !== "mouse") task = taskAt(e.target as HTMLElement);
}

// A right click opens the menu instead of starting to edit a title.
function onmousedown(e: MouseEvent) {
  const el = e.target as HTMLElement;
  if (e.button === 2 && field(el) && el !== document.activeElement)
    e.preventDefault();
}

// Off a row, or in a title being edited, the browser shows its own menu.
function oncontextmenu(e: MouseEvent) {
  const el = e.target as HTMLElement;
  task = taskAt(el);
  if (!task || (field(el) && el === document.activeElement))
    e.stopPropagation();
}
</script>

<ContextMenu
  bind:open
  onOpenChange={(o) => {
    if (!o) return;
    if (task) onopen?.(task);
    else open = false;
  }}
>
  {#snippet menu()}
    {#if task}<TaskMenu {task} close={() => (open = false)} />{/if}
  {/snippet}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="contents" {onpointerdown} {onmousedown} {oncontextmenu}>{@render children()}</div>
</ContextMenu>
