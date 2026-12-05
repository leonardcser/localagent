<script lang="ts">
import CircleAlert from "@lucide/svelte/icons/circle-alert";
import X from "@lucide/svelte/icons/x";
import { toasts } from "./toast.svelte.ts";

let { class: className = "" }: { class?: string } = $props();
</script>

<!-- Bottom center, above the iPhone tab bar (the shell passes the offset). -->
<div
  class="pointer-events-none fixed inset-x-0 z-[60] flex flex-col items-center gap-2 px-4 {className}"
  aria-live="polite"
>
  {#each toasts.items as t (t.id)}
    <div
      role={t.kind === "error" ? "alert" : "status"}
      class="pointer-events-auto flex min-h-ctl-lg max-w-md items-center gap-2 rounded-lg bg-raised py-1 pl-3 pr-1 text-base text-fg shadow-float animate-[rise-in_180ms_var(--ease-out)]"
    >
      {#if t.kind === "error"}<CircleAlert class="size-icon shrink-0 text-danger" strokeWidth={1.75} />{/if}
      <span class="min-w-0 flex-1 py-1">{t.message}</span>
      {#if t.action}
        <button
          type="button"
          class="h-ctl-sm rounded-sm px-2 font-medium text-accent hover:bg-hover"
          onclick={() => {
            t.action?.run();
            toasts.dismiss(t.id);
          }}>{t.action.label}</button
        >
      {/if}
      <button
        type="button"
        aria-label="Dismiss"
        class="flex size-ctl-sm items-center justify-center rounded-sm text-fg-subtle hover:bg-hover hover:text-fg"
        onclick={() => toasts.dismiss(t.id)}
      >
        <X class="size-3.5" />
      </button>
    </div>
  {/each}
</div>
