<script lang="ts">
import FileText from "@lucide/svelte/icons/file-text";
import { mediaUrl } from "#lib/api/chat.ts";
import { clockTime } from "#lib/domain/dates.ts";

let {
  content,
  media,
  timestamp,
  queued,
}: { content: string; media: string[]; timestamp: string; queued: boolean } =
  $props();

const isAudio = (name: string) =>
  /\.(mp3|wav|ogg|webm|m4a|aac|flac|opus)$/i.test(name);
const isImage = (name: string) => /\.(png|jpe?g|gif|webp|heic)$/i.test(name);
const fileName = (name: string) => name.split("/").pop() ?? name;
</script>

<div class="group flex flex-col items-end gap-1 pl-12" title={clockTime(new Date(timestamp))}>
  {#each media as name (name)}
    {#if isImage(name)}
      <img src={mediaUrl(name)} alt={fileName(name)} class="max-h-60 max-w-full rounded-lg border border-border object-cover" loading="lazy" />
    {:else if isAudio(name)}
      <audio controls preload="none" src={mediaUrl(name)} class="h-9 w-64 max-w-full"><track kind="captions" /></audio>
    {:else}
      <a
        href={mediaUrl(name)}
        target="_blank"
        rel="noopener"
        class="inline-flex h-ctl-md max-w-64 items-center gap-2 rounded-md bg-fill px-2.5 text-sm text-fg-muted hover:bg-fill-strong"
      >
        <FileText class="size-icon shrink-0" strokeWidth={1.75} />
        <span class="truncate">{fileName(name)}</span>
      </a>
    {/if}
  {/each}
  {#if content}
    <div class="max-w-[min(36rem,100%)] whitespace-pre-wrap break-words rounded-xl rounded-br-sm bg-fill px-3.5 py-2 text-base text-fg">
      {content}
    </div>
  {/if}
  {#if queued}<span class="text-xs text-fg-subtle">Queued</span>{/if}
</div>
