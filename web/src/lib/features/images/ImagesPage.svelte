<script lang="ts">
import Ellipsis from "@lucide/svelte/icons/ellipsis";
import ImageIcon from "@lucide/svelte/icons/image";
import PowerOff from "@lucide/svelte/icons/power-off";
import { onMount } from "svelte";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import type { ImageJobType } from "#lib/api/types.ts";
import { images } from "#lib/stores/images.svelte.ts";
import EmptyState from "#lib/ui/EmptyState.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import ListSection from "#lib/ui/ListSection.svelte";
import Menu from "#lib/ui/Menu.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import Page from "#lib/ui/Page.svelte";
import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
import Skeleton from "#lib/ui/Skeleton.svelte";
import Toolbar from "#lib/ui/Toolbar.svelte";
import GalleryTile from "./GalleryTile.svelte";
import ImageComposer from "./ImageComposer.svelte";

let composer = $state<ImageComposer>();
let scrollEl = $state<HTMLElement>();
let lightbox = $state<string | null>(null);
let dragging = $state(false);
let now = $state(Date.now());

const modes: { value: ImageJobType; label: string }[] = [
  { value: "generate", label: "Generate" },
  { value: "edit", label: "Edit" },
  { value: "upscale", label: "Upscale" },
];

onMount(() => {
  images.viewing = true;
  void images.load();
  return () => {
    images.viewing = false;
  };
});

// Elapsed times tick only while something runs.
$effect(() => {
  if (images.running === 0) return;
  const t = setInterval(() => (now = Date.now()), 1000);
  return () => clearInterval(t);
});

// Reuse and Edit bring the composer back into view.
$effect(() => {
  if (images.focusRequest) scrollEl?.scrollTo({ top: 0, behavior: "smooth" });
});

// "n" (new) lands here with ?new: focus the prompt.
$effect(() => {
  if (!page.url.searchParams.has("new")) return;
  images.focusRequest++;
  const url = new URL(page.url.href);
  url.searchParams.delete("new");
  void goto(url, { replace: true, reset: false });
});

const hasFiles = (e: DragEvent) =>
  e.dataTransfer?.types.includes("Files") ?? false;

function ondragover(e: DragEvent) {
  if (!hasFiles(e)) return;
  e.preventDefault();
  dragging = true;
}

function ondrop(e: DragEvent) {
  if (!hasFiles(e)) return;
  e.preventDefault();
  dragging = false;
  composer?.addFiles([...(e.dataTransfer?.files ?? [])]);
}

function onpaste(e: ClipboardEvent) {
  const el = e.target as HTMLElement | null;
  if (el && ["INPUT", "TEXTAREA"].includes(el.tagName)) return;
  const files = [...(e.clipboardData?.files ?? [])];
  if (files.some((f) => f.type.startsWith("image/"))) {
    e.preventDefault();
    composer?.addFiles(files);
  }
}

const loadLightbox = () => import("./Lightbox.svelte");
</script>

<svelte:window
  {ondragover}
  {ondrop}
  ondragleave={(e) => {
    if (!e.relatedTarget) dragging = false;
  }}
  {onpaste}
/>

<Page title="Images" width="full" bind:scrollEl>
  {#snippet actions()}
    <Toolbar label="Image tools">
      <SegmentedControl label="Mode" options={modes} bind:value={images.draft.mode} />
      <Menu>
        {#snippet trigger({ props })}
          <IconButton {...props} icon={Ellipsis} label="More" />
        {/snippet}
        <MenuItem
          icon={PowerOff}
          label={images.models?.loaded_model ? `Unload ${images.models.loaded_model}` : "No model loaded"}
          disabled={!images.models?.loaded_model}
          onSelect={() => images.unload()}
        />
      </Menu>
    </Toolbar>
  {/snippet}

  <ImageComposer bind:this={composer} {dragging} />

  {#if !images.loaded}
    <div class="grid grid-cols-[repeat(auto-fill,minmax(10rem,1fr))] gap-2 px-gutter pt-6 md:grid-cols-[repeat(auto-fill,minmax(12rem,1fr))]">
      {#each { length: 4 }, i (i)}<Skeleton class="aspect-square rounded-md" />{/each}
    </div>
  {:else if images.days.length === 0}
    <EmptyState
      icon={ImageIcon}
      title="No images yet"
      description="Describe an image above, or drop a picture here to edit or upscale it."
    />
  {:else}
    {#each images.days as day (day.day)}
      <ListSection title={day.title} count={day.items.filter((i) => i.kind === "image").length || undefined}>
        <div
          class="grid grid-cols-[repeat(auto-fill,minmax(10rem,1fr))] gap-2 px-gutter pt-2 md:grid-cols-[repeat(auto-fill,minmax(12rem,1fr))]"
        >
          {#each day.items as item (item.key)}
            <GalleryTile {item} {now} onopen={() => (lightbox = item.key)} />
          {/each}
        </div>
      </ListSection>
    {/each}
  {/if}
</Page>

{#if lightbox}
  {#await loadLightbox() then { default: Lightbox }}
    <Lightbox bind:current={lightbox} />
  {/await}
{/if}
