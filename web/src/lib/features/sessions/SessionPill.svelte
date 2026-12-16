<script lang="ts">
import Play from "@lucide/svelte/icons/play";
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
let working = $derived(sessions.current);
let elapsed = $derived(working ? timer(sessions.today(working)) : "");
let label = $derived(working ? sessionLabel(working) : "");
</script>

<!-- The running or paused session, wherever the user is: what it is for, the
     day's time on it, and a button to stop or resume it. -->
{#if working}
  {@const action = running
    ? { label: "Stop", icon: Square, run: () => sessions.stop() }
    : { label: "Resume", icon: Play, run: () => sessions.resume() }}
  {@const tone = running ? "bg-focus/12 text-focus" : "bg-fill text-fg-muted"}
  {@const hover = running ? "hover:bg-focus/18" : "hover:bg-fill-strong hover:text-fg"}
  {#if compact}
    <Tooltip label="{running ? '' : 'Paused · '}{label} · {elapsed}" side="right">
      {#snippet trigger({ props })}
        <button {...props} type="button" aria-label="{action.label} {label}, {elapsed}" onclick={action.run}
          class={cn("group flex h-ctl-md w-full items-center justify-center rounded-md", tone, hover, className)}>
          {#if running}
            <span class="size-2 rounded-full bg-focus group-hover:hidden animate-[pulse-dot_2s_ease-in-out_infinite]"></span>
            <Square class="hidden size-3.5 fill-current group-hover:block" />
          {:else}
            <Play class="size-3.5 fill-current" />
          {/if}
        </button>
      {/snippet}
    </Tooltip>
  {:else}
    <div role="status" aria-label={running ? "Session running" : "Session paused"} class={cn("flex h-ctl-md items-center gap-1 rounded-md pr-1 pl-2.5", tone, className)}>
      {#if running}
        <span aria-hidden="true" class="size-2 shrink-0 rounded-full bg-focus animate-[pulse-dot_2s_ease-in-out_infinite]"></span>
        <button type="button" class="flex min-w-0 flex-1 items-center gap-2 self-stretch pl-1.5 text-left" onclick={() => sessionUi.edit(running)}>
          <span class="min-w-0 flex-1 truncate text-sm font-medium text-fg">{label}</span>
          <span class="shrink-0 text-sm font-semibold tabular-nums">{elapsed}</span>
        </button>
      {:else}
        <span class="flex min-w-0 flex-1 items-center gap-2">
          <span class="min-w-0 flex-1 truncate text-sm font-medium">Paused · {label}</span>
          <span class="shrink-0 text-sm tabular-nums">{elapsed}</span>
        </span>
      {/if}
      <Tooltip label={action.label}>
        {#snippet trigger({ props })}
          <button {...props} type="button" aria-label="{action.label} session" onclick={action.run}
            class={cn("grid size-7 shrink-0 place-items-center rounded-sm", hover)}>
            <action.icon class="size-3.5 fill-current" />
          </button>
        {/snippet}
      </Tooltip>
    </div>
  {/if}
{/if}
