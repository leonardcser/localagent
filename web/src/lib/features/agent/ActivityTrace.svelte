<script lang="ts">
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import type { ActivityEvent } from "#lib/api/types.ts";
import { traceSteps, traceSummary, traceText } from "#lib/domain/timeline.ts";
import { cn } from "#lib/ui/cn.ts";
import Spinner from "#lib/ui/Spinner.svelte";

let { trace, live = false }: { trace: ActivityEvent[]; live?: boolean } =
  $props();

let open = $state(false);
let steps = $derived(traceSteps(trace));
let current = $derived.by(() => {
  const last = trace[trace.length - 1];
  const tool = last?.detail?.tool;
  return typeof tool === "string" ? `Using ${tool}` : "Thinking";
});

function duration(ms: unknown): string | undefined {
  if (typeof ms !== "number") return;
  return ms < 1000 ? `${ms} ms` : `${(ms / 1000).toFixed(1)} s`;
}

function hasParams(v: unknown): boolean {
  return v != null && !(typeof v === "object" && Object.keys(v).length === 0);
}
</script>

{#snippet block(label: string, body: string)}
  <div class="mt-1 rounded-md bg-fill">
    <div class="px-2 pt-1.5 text-xs text-fg-subtle">{label}</div>
    <pre class="max-h-48 overflow-auto px-2 pt-0.5 pb-2 font-mono text-xs whitespace-pre-wrap break-words text-fg-muted">{body}</pre>
  </div>
{/snippet}

<!-- A turn that answered straight away has nothing to show, so no disclosure. -->
{#if live || steps.length > 0}
  <div class="text-sm text-fg-subtle">
    <button
      type="button"
      class="-ml-1 inline-flex h-6 max-w-full items-center gap-1 rounded-sm px-1 hover:bg-hover hover:text-fg-muted"
      aria-expanded={open}
      disabled={live && steps.length === 0}
      onclick={() => (open = !open)}
    >
      {#if live}
        <Spinner class="size-3 border-[1.5px]" />
        <span class="truncate">{current}…</span>
      {:else}
        <ChevronRight class={cn("size-3.5 shrink-0 transition-transform duration-150", open && "rotate-90")} strokeWidth={2} />
        <span class="truncate">{traceSummary(trace)}</span>
      {/if}
    </button>
    {#if open && steps.length > 0}
      <ol class="mt-1 mb-2 flex flex-col gap-3 border-l border-border pl-3">
        {#each steps as step, i (i)}
          <li class="min-w-0">
            {#if step.kind === "thought"}
              <p class="py-0.5 whitespace-pre-wrap break-words text-fg-muted">{step.text}</p>
            {:else}
              {@const e = step.event}
              {@const failed = e.event_type === "llm_error" || e.detail?.status === "error"}
              {@const took = duration(e.detail?.elapsed_ms)}
              <div class="flex min-w-0 items-center gap-2 py-0.5">
                <span class={cn("size-1.5 shrink-0 rounded-full", failed ? "bg-danger" : "bg-fg-subtle")}></span>
                <span class="truncate font-mono text-xs text-fg-muted">{e.detail?.tool ?? e.message}</span>
                {#if failed}<span class="text-xs text-danger">failed</span>{/if}
                {#if took}<span class="ml-auto shrink-0 text-xs tabular-nums">{took}</span>{/if}
              </div>
              {#if hasParams(e.detail?.params)}{@render block("Input", traceText(e.detail?.params))}{/if}
              {#if e.detail?.result != null}{@render block("Output", traceText(e.detail.result))}{/if}
            {/if}
          </li>
        {/each}
      </ol>
    {/if}
  </div>
{/if}
