<script lang="ts">
import AlarmClock from "@lucide/svelte/icons/alarm-clock";
import Sparkle from "@lucide/svelte/icons/sparkle";
import X from "@lucide/svelte/icons/x";
import type { ActivityEvent } from "#lib/api/types.ts";
import { clockTime } from "#lib/domain/dates.ts";
import { cn } from "#lib/ui/cn.ts";
import IconButton from "#lib/ui/IconButton.svelte";
import ActivityTrace from "./ActivityTrace.svelte";
import Prose from "./Prose.svelte";

let {
  content,
  timestamp,
  count,
  trace,
  ondismiss,
}: {
  content: string;
  timestamp: string;
  count: number;
  trace: ActivityEvent[];
  ondismiss: () => void;
} = $props();

let reminder = $derived(/^\s*(⏰|reminder\b)/i.test(content));
let long = $derived(content.length > 220 || content.split("\n").length > 3);
let expanded = $state(false);
</script>

<!-- An agent-initiated message: reminder, check-in, digest. -->
<article class="group rounded-lg border border-border px-3.5 pt-2 pb-2.5">
  <header class="flex h-ctl-sm items-center gap-2 text-sm text-fg-subtle">
    {#if reminder}
      <AlarmClock class="size-3.5 text-accent" strokeWidth={2} />
      <span class="font-medium text-fg-muted">Reminder</span>
    {:else}
      <Sparkle class="size-3.5" strokeWidth={2} />
      <span class="font-medium text-fg-muted">Check-in</span>
    {/if}
    <time datetime={timestamp} class="tabular-nums">{clockTime(new Date(timestamp))}</time>
    {#if count > 1}
      <span class="rounded-xs bg-fill px-1.5 text-xs tabular-nums" title="Sent {count} times">×{count}</span>
    {/if}
    <IconButton
      size="sm"
      icon={X}
      label="Dismiss"
      class="ml-auto -mr-2 opacity-0 transition-opacity group-focus-within:opacity-100 group-hover:opacity-100 touch:opacity-100"
      onclick={ondismiss}
    />
  </header>
  <div class={cn("relative", long && !expanded && "max-h-[4.5lh] overflow-hidden")}>
    <Prose source={content} class="text-base text-fg" />
    {#if long && !expanded}
      <div class="pointer-events-none absolute inset-x-0 bottom-0 h-8 bg-gradient-to-t from-bg"></div>
    {/if}
  </div>
  {#if long}
    <button type="button" class="mt-1 text-sm font-medium text-accent hover:underline" onclick={() => (expanded = !expanded)}>
      {expanded ? "Show less" : "Show more"}
    </button>
  {/if}
  {#if expanded && trace.length > 0}<div class="mt-1"><ActivityTrace {trace} /></div>{/if}
</article>
