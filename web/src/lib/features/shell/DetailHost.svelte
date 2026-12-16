<script lang="ts">
import TaskDetail from "#lib/features/tasks/TaskDetail.svelte";
import { voice } from "#lib/features/voice/voice.svelte.ts";
import { taskUi } from "#lib/features/tasks/taskUi.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Drawer from "#lib/ui/Drawer.svelte";
import { detail } from "./detail.svelte.ts";

// The one detail drawer, on any page: the open task, else the page's own.
let task = $derived(taskUi.openId ? tasks.byId.get(taskUi.openId) : undefined);
let page = $derived(task ? null : detail.page);

// Deleted elsewhere (another device, the agent): close.
$effect(() => {
  if (taskUi.openId && tasks.loaded && !task) taskUi.close();
});

function onkeydown(e: KeyboardEvent) {
  if (e.key !== "Escape" || !task || e.defaultPrevented) return;
  const el = e.target as HTMLElement;
  if (el.closest("[role=menu],[role=dialog],[data-popover-content]")) return;
  if (["INPUT", "TEXTAREA"].includes(el.tagName)) {
    el.blur();
    return;
  }
  e.preventDefault();
  taskUi.close();
}
</script>

<svelte:window {onkeydown} />

<Drawer
  open={!!task || !!page}
  title={task?.title ?? page?.title ?? "Details"}
  overlay={detail.overlay}
  fill={!!task}
  modal={voice.active}
  onclose={() => (task ? taskUi.close() : page?.close())}
>
  {#snippet children(sheet)}
    {#if task}
      {#key task.id}<TaskDetail {task} {sheet} />{/key}
    {:else if page}
      {@render page.body(sheet)}
    {/if}
  {/snippet}
</Drawer>
