<script lang="ts">
import CircleAlert from "@lucide/svelte/icons/circle-alert";
import X from "@lucide/svelte/icons/x";
import type { ClassValue } from "svelte/elements";
import { cn } from "./cn.ts";
import { toasts } from "./toast.svelte.ts";

let { class: className }: { class?: ClassValue } = $props();
</script>

<!-- Bottom center, above the iPhone tab bar (the shell passes the offset). A
     phone shows only the newest, beside the floating add button if there is one. -->
<div
  class={["pointer-events-none fixed inset-x-0 z-[60] flex flex-col items-center gap-2 px-4 max-md:in-[:root:has([data-fab])]:pr-21", className]}
  aria-live="polite"
>
  {#each toasts.items as t (t.id)}
    {@const error = t.kind === "error"}
    {@const Icon = error ? CircleAlert : t.icon}
    <div
      role={error ? "alert" : "status"}
      class="pointer-events-auto flex min-h-ctl-lg max-w-full items-center gap-2 rounded-xl bg-raised p-1 text-base text-fg shadow-float animate-[rise-in_180ms_var(--ease-out)] max-md:not-last:hidden md:max-w-md"
    >
      {#if Icon}
        <span class={cn("grid size-ctl-sm shrink-0 place-items-center rounded-full bg-current/12", error ? "text-danger" : "text-fg-muted")} style:color={t.color}>
          <Icon class="size-icon" strokeWidth={2} aria-hidden="true" />
        </span>
      {/if}
      {#if error}
        <span class="min-w-0 flex-1 py-1">
          <span class="block font-medium">{t.message}</span>
          {#if t.detail}<span class="block text-sm text-fg-muted [overflow-wrap:anywhere]">{t.detail}</span>{/if}
        </span>
      {:else}
        <span class={cn("flex min-w-0 flex-1 gap-2", !Icon && "pl-2", !t.action && "pr-2")}>
          <span class={t.detail ? "truncate" : ""}>{t.message}</span>
          {#if t.detail}<span class="shrink-0 text-fg-muted">{t.detail}</span>{/if}
        </span>
      {/if}
      {#if t.action}
        <button
          type="button"
          class="h-ctl-md shrink-0 rounded-md px-3 font-medium text-accent hover:bg-hover"
          onclick={() => {
            t.action?.run();
            toasts.dismiss(t.id);
          }}>{t.action.label}</button
        >
      {/if}
      <button
        type="button"
        aria-label="Dismiss"
        class={cn("flex size-ctl-sm shrink-0 items-center justify-center rounded-sm text-fg-subtle hover:bg-hover hover:text-fg", !error && "max-md:hidden")}
        onclick={() => toasts.dismiss(t.id)}
      >
        <X class="size-3.5" />
      </button>
    </div>
  {/each}
</div>
