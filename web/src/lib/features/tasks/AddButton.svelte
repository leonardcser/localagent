<script lang="ts">
import Plus from "@lucide/svelte/icons/plus";
import { sessions } from "#lib/stores/sessions.svelte.ts";
import { cn } from "#lib/ui/cn.ts";
import { taskUi } from "./taskUi.svelte.ts";
</script>

<!-- iPhone: the floating add button above the tab bar (and the session pill)
     focuses the quick add. -->
{#if taskUi.selected.size < 2}
<button
  type="button"
  data-fab
  aria-label="New task"
  class={cn(
    "fixed right-4 z-20 flex size-14 items-center justify-center rounded-full bg-accent text-accent-fg shadow-float transition-transform active:scale-95 md:hidden",
    sessions.current
      ? "bottom-[calc(var(--tabbar-height)+var(--spacing-ctl-md)+1.625rem)]"
      : "bottom-[calc(var(--tabbar-height)+1.125rem)]",
  )}
  onclick={() => taskUi.newTask()}
>
  <Plus class="size-6" strokeWidth={2} />
</button>
{/if}
