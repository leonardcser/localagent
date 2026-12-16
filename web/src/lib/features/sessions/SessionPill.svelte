<script lang="ts">
import Square from "@lucide/svelte/icons/square";
import { timer } from "#lib/domain/sessions.ts";
import { sessions } from "#lib/stores/sessions.svelte.ts";
import { cn } from "#lib/ui/cn.ts";
import Tooltip from "#lib/ui/Tooltip.svelte";
import { sessionLabel } from "./label.ts";
import { sessionUi } from "./sessionUi.svelte.ts";

let {
  compact = false,
  class: className,
}: {
  /** The icon rail: the timer alone. */
  compact?: boolean;
  class?: string;
} = $props();
let running = $derived(sessions.running);
let elapsed = $derived(running ? timer(sessions.now - running.startAt) : "");
let label = $derived(running ? sessionLabel(running) : "");
</script>

<!-- The running session, wherever the user is: what it is for, how long it
     has run, and a stop button. -->
{#if running}
  {#if compact}
    <Tooltip label="{label} · {elapsed}" side="right">
      {#snippet trigger({ props })}
        <button {...props} type="button" aria-label="Stop {label}, {elapsed}" onclick={() => sessions.stop()}
          class={cn("group flex h-ctl-md w-full items-center justify-center rounded-md bg-focus/12 text-focus hover:bg-focus/18", className)}>
          <span class="size-2 rounded-full bg-focus group-hover:hidden animate-[pulse-dot_2s_ease-in-out_infinite]"></span>
          <Square class="hidden size-3.5 fill-current group-hover:block" />
        </button>
      {/snippet}
    </Tooltip>
  {:else}
    <div role="status" aria-label="Session running" class={cn("flex h-ctl-md items-center gap-1 rounded-md bg-focus/12 pr-1 pl-2.5 text-focus", className)}>
      <span aria-hidden="true" class="size-2 shrink-0 rounded-full bg-focus animate-[pulse-dot_2s_ease-in-out_infinite]"></span>
      <button type="button" class="flex min-w-0 flex-1 items-center gap-2 self-stretch pl-1.5 text-left" onclick={() => sessionUi.edit(running)}>
        <span class="min-w-0 flex-1 truncate text-sm font-medium text-fg">{label}</span>
        <span class="shrink-0 text-sm font-semibold tabular-nums">{elapsed}</span>
      </button>
      <Tooltip label="Stop">
        {#snippet trigger({ props })}
          <button {...props} type="button" aria-label="Stop session" onclick={() => sessions.stop()}
            class="grid size-7 shrink-0 place-items-center rounded-sm hover:bg-focus/18">
            <Square class="size-3.5 fill-current" />
          </button>
        {/snippet}
      </Tooltip>
    </div>
  {/if}
{/if}
