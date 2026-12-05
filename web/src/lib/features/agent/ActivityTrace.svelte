<script lang="ts">
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import type { ActivityEvent } from "#lib/api/types.ts";
import { traceSummary } from "#lib/domain/timeline.ts";
import { cn } from "#lib/ui/cn.ts";
import Spinner from "#lib/ui/Spinner.svelte";

let { trace, live = false }: { trace: ActivityEvent[]; live?: boolean } =
  $props();

let open = $state(false);
let tools = $derived(
  trace.filter(
    (e) => e.event_type === "tool_exec" || e.event_type === "llm_error",
  ),
);
let current = $derived.by(() => {
  const last = trace[trace.length - 1];
  const tool = last?.detail?.tool;
  return typeof tool === "string" ? `Using ${tool}` : "Thinking";
});

function text(v: unknown): string {
  if (typeof v === "string") {
    try {
      return JSON.stringify(JSON.parse(v), null, 2);
    } catch {
      return v;
    }
  }
  return JSON.stringify(v, null, 2);
}
</script>

<div class="text-sm text-fg-subtle">
  <button
    type="button"
    class="-ml-1 inline-flex h-6 max-w-full items-center gap-1 rounded-sm px-1 hover:bg-hover hover:text-fg-muted"
    aria-expanded={open}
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
  {#if open}
    <ol class="mt-1 mb-2 flex flex-col gap-1 border-l border-border pl-3">
      {#each tools as e, i (i)}
        {@const failed = e.event_type === "llm_error" || e.detail?.status === "error"}
        <li>
          <details class="group/tool">
            <summary class="flex cursor-default list-none items-center gap-2 py-0.5 hover:text-fg-muted">
              <span class={cn("size-1.5 shrink-0 rounded-full", failed ? "bg-danger" : "bg-fg-subtle")}></span>
              <span class="truncate font-mono text-xs">{e.detail?.tool ?? e.message}</span>
            </summary>
            {#if e.detail?.params}
              <pre class="mt-1 max-h-48 overflow-auto rounded-sm bg-fill p-2 font-mono text-xs whitespace-pre-wrap break-all">{text(e.detail.params)}</pre>
            {/if}
            {#if e.detail?.result != null}
              <pre class="mt-1 max-h-48 overflow-auto rounded-sm bg-fill p-2 font-mono text-xs whitespace-pre-wrap break-words">{text(e.detail.result)}</pre>
            {/if}
          </details>
        </li>
      {/each}
    </ol>
  {/if}
</div>
