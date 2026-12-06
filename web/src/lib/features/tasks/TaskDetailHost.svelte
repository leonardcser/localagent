<script lang="ts">
import { MediaQuery } from "svelte/reactivity";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Dialog from "#lib/ui/Dialog.svelte";
import TaskDetail from "./TaskDetail.svelte";
import { taskUi } from "./taskUi.svelte.ts";

// The one place a task opens, on any page: a side panel next to the page on
// wide screens, a sheet on the iPhone.
const wide = new MediaQuery("min-width: 900px");

let task = $derived(taskUi.openId ? tasks.byId.get(taskUi.openId) : undefined);

// Deleted elsewhere (another device, the agent): close.
$effect(() => {
  if (taskUi.openId && tasks.loaded && !task) taskUi.close();
});

function onkeydown(e: KeyboardEvent) {
  if (e.key !== "Escape" || !task || e.defaultPrevented || !wide.current)
    return;
  const el = e.target as HTMLElement;
  if (el.closest("[role=menu],[role=dialog],[data-popover-content]")) return;
  if (["INPUT", "TEXTAREA"].includes(el.tagName)) {
    el.blur();
    return;
  }
  e.preventDefault();
  taskUi.close();
}

// Drag the sheet's header down to dismiss it.
let dragY = $state(0);
let startY = 0;
</script>

<svelte:window {onkeydown} />

{#if task && wide.current}
  <aside aria-label="Task" class="w-90 shrink-0 border-l border-border">
    {#key task.id}<TaskDetail {task} />{/key}
  </aside>
{:else if !wide.current}
  <Dialog
    bind:open={() => !!task, (v) => !v && taskUi.close()}
    title={task?.title ?? "Task"}
    hideTitle
    class="h-[calc(100dvh-env(safe-area-inset-top)-0.75rem)] max-h-none pb-0 bg-bg"
  >
    <div
      class="flex min-h-0 flex-1 flex-col"
      style:transform={dragY ? `translateY(${dragY}px)` : undefined}
    >
      <div
        class="flex h-5 shrink-0 items-center justify-center"
        aria-hidden="true"
        ontouchstart={(e) => (startY = e.touches[0].clientY)}
        ontouchmove={(e) => (dragY = Math.max(0, e.touches[0].clientY - startY))}
        ontouchend={() => {
          if (dragY > 96) taskUi.close();
          dragY = 0;
        }}
      >
        <span class="h-1 w-9 rounded-full bg-fill-strong"></span>
      </div>
      {#if task}
        {#key task.id}<TaskDetail {task} sheet />{/key}
      {/if}
    </div>
  </Dialog>
{/if}
