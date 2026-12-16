<script lang="ts">
import Check from "@lucide/svelte/icons/check";
import Copy from "@lucide/svelte/icons/copy";
import Square from "@lucide/svelte/icons/square";
import Volume2 from "@lucide/svelte/icons/volume-2";
import { mediaUrl } from "#lib/api/chat.ts";
import type { ActivityEvent } from "#lib/api/types.ts";
import { clockTime } from "#lib/domain/dates.ts";
import { shownIn } from "#lib/domain/shown.ts";
import IconButton from "#lib/ui/IconButton.svelte";
import ActivityTrace from "./ActivityTrace.svelte";
import Prose from "./Prose.svelte";
import ShownItems from "./ShownItems.svelte";
import { readAloud } from "./readAloud.svelte.ts";

let {
  key,
  content,
  media = [],
  timestamp,
  trace,
}: {
  key: string;
  content: string;
  media?: string[];
  timestamp: string;
  trace: ActivityEvent[];
} = $props();

let copied = $state(false);

function copy() {
  void navigator.clipboard.writeText(content);
  copied = true;
  setTimeout(() => (copied = false), 1200);
}

let speaking = $derived(readAloud.current === key);
</script>

<article class="group flex flex-col gap-1">
  {#if trace.length > 0}<ActivityTrace {trace} />{/if}
  {#each shownIn(trace) as view, i (i)}<ShownItems {view} />{/each}
  {#each media as name (name)}
    <a href={mediaUrl(name)} target="_blank" rel="noopener" class="self-start">
      <img src={mediaUrl(name)} alt="" class="max-h-96 max-w-full rounded-lg border border-border" loading="lazy" />
    </a>
  {/each}
  {#if content}<Prose source={content} class="text-base text-fg" />{/if}
  <div
    class="-ml-1.5 flex h-ctl-sm items-center gap-0.5 opacity-0 transition-opacity duration-100 group-focus-within:opacity-100 group-hover:opacity-100 touch:opacity-100"
  >
    <IconButton size="sm" icon={copied ? Check : Copy} label={copied ? "Copied" : "Copy"} onclick={copy} />
    <IconButton
      size="sm"
      icon={speaking ? Square : Volume2}
      label={speaking ? "Stop reading" : "Read aloud"}
      onclick={() => readAloud.toggle(key, content)}
    />
    <time class="ml-1 text-xs tabular-nums text-fg-subtle" datetime={timestamp}>{clockTime(new Date(timestamp))}</time>
  </div>
</article>
