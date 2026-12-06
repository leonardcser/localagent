<script lang="ts">
import Plus from "@lucide/svelte/icons/plus";
import { taskUi } from "./taskUi.svelte.ts";
</script>

<!-- iPhone: the floating add button above the tab bar focuses the quick add. -->
{#if taskUi.selected.size < 2}
<button
  type="button"
  aria-label="New task"
  class="fixed right-4 bottom-[calc(env(safe-area-inset-bottom)+4.25rem)] z-20 flex size-14 items-center justify-center rounded-full bg-accent text-accent-fg shadow-float transition-transform active:scale-95 md:hidden"
  onclick={() => taskUi.newTask()}
>
  <Plus class="size-6" strokeWidth={2} />
</button>
{/if}
