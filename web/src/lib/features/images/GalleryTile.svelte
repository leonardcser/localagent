<script lang="ts">
import CircleAlert from "@lucide/svelte/icons/circle-alert";
import Download from "@lucide/svelte/icons/download";
import Expand from "@lucide/svelte/icons/expand";
import Maximize from "@lucide/svelte/icons/maximize-2";
import Pencil from "@lucide/svelte/icons/pencil";
import RotateCcw from "@lucide/svelte/icons/rotate-ccw";
import Trash from "@lucide/svelte/icons/trash-2";
import X from "@lucide/svelte/icons/x";
import { elapsed, type GalleryItem, jobsAhead } from "#lib/domain/images.ts";
import { images } from "#lib/stores/images.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import ContextMenu from "#lib/ui/ContextMenu.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import MenuSeparator from "#lib/ui/MenuSeparator.svelte";
import Spinner from "#lib/ui/Spinner.svelte";
import { download } from "./download.ts";

let {
  item,
  now,
  onopen,
}: {
  item: GalleryItem;
  /** Current time, ticking while jobs run. */
  now: number;
  onopen: () => void;
} = $props();

let loaded = $state(false);
let upscaleModel = $derived(images.draft.model.upscale);
</script>

{#if item.kind === "image"}
  {@const { job, index } = item}
  {@const url = images.url(job.id, index)}
  <ContextMenu>
    {#snippet menu()}
      <MenuItem icon={Expand} label="Open" onSelect={onopen} />
      <MenuItem icon={RotateCcw} label="Reuse prompt" onSelect={() => images.reuse(job)} />
      <MenuItem icon={Pencil} label="Edit" onSelect={() => images.editFrom(job.id, index)} />
      {#if upscaleModel}
        <MenuItem icon={Maximize} label="Upscale" onSelect={() => images.upscale(job.id, index, upscaleModel)} />
      {/if}
      <MenuItem icon={Download} label="Download" onSelect={() => download(url, job.id, index)} />
      <MenuSeparator />
      <MenuItem icon={Trash} label="Delete" danger onSelect={() => images.removeImage(job.id, index)} />
    {/snippet}
    <button
      type="button"
      class="relative block aspect-square w-full overflow-hidden rounded-md bg-fill focus-visible:outline-offset-2"
      aria-label={job.prompt || "Upscaled image"}
      onclick={onopen}
    >
      <img
        src={url}
        alt=""
        loading="lazy"
        decoding="async"
        width={job.width || undefined}
        height={job.height || undefined}
        class="size-full object-cover transition-[opacity,scale] duration-200 hover:scale-[1.02] {loaded ? 'opacity-100' : 'opacity-0'}"
        onload={() => (loaded = true)}
      />
    </button>
  </ContextMenu>
{:else if item.kind === "pending"}
  {@const { job } = item}
  {@const ahead = jobsAhead(images.jobs, job)}
  <div class="group relative flex aspect-square flex-col items-center justify-center gap-2 rounded-md bg-fill p-3 text-center">
    <Spinner />
    <p class="text-sm text-fg-muted tabular-nums">
      {#if job.status === "generating"}
        {job.type === "upscale" ? "Upscaling" : "Generating"} {elapsed(job.created_at, now)}
      {:else}
        Queued{ahead > 0 ? `, ${ahead} ahead` : ""}
      {/if}
    </p>
    {#if item.slot === 0 && job.prompt}
      <p class="line-clamp-2 max-w-full text-xs text-fg-subtle">{job.prompt}</p>
    {/if}
    {#if item.slot === 0}
      <IconButton
        icon={X}
        label="Cancel"
        size="sm"
        class="absolute top-1 right-1 opacity-0 group-hover:opacity-100 focus-visible:opacity-100 touch:opacity-100"
        onclick={() => images.dismiss(job.id)}
      />
    {/if}
  </div>
{:else}
  {@const { job } = item}
  <div class="flex aspect-square flex-col gap-1.5 rounded-md bg-fill p-3">
    <CircleAlert class="size-icon shrink-0 text-danger" strokeWidth={1.75} />
    <p class="text-sm font-medium text-fg">Couldn't {job.type === "upscale" ? "upscale" : "generate"}</p>
    <p class="line-clamp-4 min-h-0 text-xs break-words text-fg-subtle" title={job.error}>{job.error}</p>
    <div class="mt-auto flex gap-1">
      <Button size="sm" onclick={() => images.retry(job)}>Retry</Button>
      <Button size="sm" variant="ghost" onclick={() => images.dismiss(job.id)}>Dismiss</Button>
    </div>
  </div>
{/if}
