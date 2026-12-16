<script lang="ts">
import { dayHeading } from "#lib/domain/dates.ts";
import { shownIn } from "#lib/domain/shown.ts";
import type { Entry } from "#lib/domain/timeline.ts";
import { chat } from "#lib/stores/chat.svelte.ts";
import ActivityTrace from "./ActivityTrace.svelte";
import AgentCard from "./AgentCard.svelte";
import AgentReply from "./AgentReply.svelte";
import ErrorRow from "./ErrorRow.svelte";
import ShownItems from "./ShownItems.svelte";
import UserMessage from "./UserMessage.svelte";

let { entries }: { entries: Entry[] } = $props();
</script>

<!-- Renders a window of entries; spacing encodes grouping: tight within a
     turn, looser between turns, a labeled break between days. -->
{#each entries as entry, i (entry.key)}
  {@const prev = entries[i - 1]}
  {#if entry.kind === "day"}
    <h3 class="flex items-center gap-3 pt-8 pb-1 text-sm font-medium text-fg-subtle first:pt-2">
      {dayHeading(entry.day)}
      <span class="h-px flex-1 bg-border"></span>
    </h3>
  {:else}
    <div class={prev && prev.kind !== "day" ? (entry.kind === "reply" && prev.kind === "user" ? "pt-3" : "pt-5") : "pt-2"}>
      {#if entry.kind === "user"}
        <UserMessage content={entry.content} media={entry.media} timestamp={entry.timestamp} queued={entry.queued} />
      {:else if entry.kind === "reply"}
        <AgentReply key={entry.key} content={entry.content} media={entry.media} timestamp={entry.timestamp} trace={entry.trace} />
      {:else if entry.kind === "card"}
        <AgentCard
          content={entry.content}
          timestamp={entry.timestamp}
          count={entry.count}
          trace={entry.trace}
          ondismiss={() => chat.dismiss(entry.ids)}
        />
      {:else if entry.kind === "error"}
        <ErrorRow content={entry.content} />
      {:else if entry.kind === "stopped"}
        <ActivityTrace trace={entry.trace} />
        <p class="text-sm text-fg-subtle">Stopped</p>
      {:else if entry.kind === "trace"}
        <ActivityTrace trace={entry.trace} live={chat.processing} />
        {#each shownIn(entry.trace) as view, i (i)}<ShownItems {view} />{/each}
      {/if}
    </div>
  {/if}
{/each}
