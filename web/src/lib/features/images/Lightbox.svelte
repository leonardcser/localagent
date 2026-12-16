<script lang="ts">
import ChevronLeft from "@lucide/svelte/icons/chevron-left";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import Download from "@lucide/svelte/icons/download";
import Maximize from "@lucide/svelte/icons/maximize-2";
import Pencil from "@lucide/svelte/icons/pencil";
import RotateCcw from "@lucide/svelte/icons/rotate-ccw";
import Trash from "@lucide/svelte/icons/trash-2";
import X from "@lucide/svelte/icons/x";
import { Dialog } from "bits-ui";
import { clockTime, dayHeading, localDay } from "#lib/domain/dates.ts";
import { images } from "#lib/stores/images.svelte.ts";
import IconButton from "#lib/ui/IconButton.svelte";
import Menu from "#lib/ui/Menu.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import Toolbar from "#lib/ui/Toolbar.svelte";
import { download } from "./download.ts";

/** Key ("job:index") of the shown image; cleared to close. */
let { current = $bindable() }: { current: string | null } = $props();

let content = $state<HTMLElement | null>(null);
let position = $derived(images.images.findIndex((i) => i.key === current));
let item = $derived(position >= 0 ? images.images[position] : null);
let job = $derived(item?.job);
let url = $derived(item ? images.url(item.job.id, item.index) : "");

// The image left the gallery (deleted elsewhere): close.
$effect(() => {
  if (current && !item) current = null;
});

let meta = $derived.by(() => {
  if (!job) return "";
  const created = new Date(job.created_at);
  return [
    job.model,
    job.width && job.height ? `${job.width}×${job.height}` : "",
    job.steps ? `${job.steps} steps` : "",
    job.guidance_scale ? `guidance ${job.guidance_scale}` : "",
    job.seed !== undefined ? `seed ${job.seed}` : "",
    `${dayHeading(localDay(created))} ${clockTime(created)}`,
  ]
    .filter(Boolean)
    .join(" · ");
});

function go(step: number) {
  const next = images.images[position + step];
  if (next) current = next.key;
}

function close() {
  current = null;
}

function remove() {
  if (!item) return;
  const neighbour =
    images.images[position + 1] ?? images.images[position - 1] ?? null;
  images.removeImage(item.job.id, item.index);
  current = neighbour?.key ?? null;
}

function reuse() {
  if (!job) return;
  void images.reuse(job);
  close();
}

function edit() {
  if (!item) return;
  void images.editFrom(item.job.id, item.index);
  close();
}

function upscale(model: string) {
  if (item) void images.upscale(item.job.id, item.index, model);
}

function onkeydown(e: KeyboardEvent) {
  if (e.metaKey || e.ctrlKey || e.altKey) return;
  const actions: Record<string, () => void> = {
    ArrowLeft: () => go(-1),
    h: () => go(-1),
    ArrowRight: () => go(1),
    l: () => go(1),
    r: reuse,
    e: edit,
    d: () => item && download(url, item.job.id, item.index),
    Backspace: remove,
    Delete: remove,
  };
  const action = actions[e.key];
  if (action) {
    e.preventDefault();
    action();
  }
}

// Horizontal swipes page through images on touch screens.
let startX = 0;
let startY = 0;
function onpointerdown(e: PointerEvent) {
  startX = e.clientX;
  startY = e.clientY;
}
function onpointerup(e: PointerEvent) {
  const dx = e.clientX - startX;
  if (Math.abs(dx) > 50 && Math.abs(dx) > Math.abs(e.clientY - startY))
    go(dx < 0 ? 1 : -1);
}
</script>

<Dialog.Root
  bind:open={
    () => current !== null,
    (v) => {
      if (!v) close();
    }
  }
>
  <Dialog.Portal>
    <Dialog.Content
      class="fixed inset-0 z-50 flex flex-col bg-bg pt-safe pb-safe outline-none animate-[fade-in_140ms_var(--ease-out)]"
      bind:ref={content}
      {onkeydown}
      onOpenAutoFocus={(e) => {
        // Focus the viewer, not the Close button, so no tooltip pops up.
        e.preventDefault();
        content?.focus();
      }}
    >
      <Dialog.Title class="sr-only">Image {position + 1} of {images.images.length}</Dialog.Title>
      <header class="flex h-13 shrink-0 items-center gap-2 px-gutter touch:h-14">
        <IconButton icon={X} label="Close" shortcut="esc" onclick={close} />
        <span class="text-sm text-fg-subtle tabular-nums">{position + 1} of {images.images.length}</span>
        <Toolbar label="Image actions" class="ml-auto">
          <IconButton icon={RotateCcw} label="Reuse prompt" shortcut="r" onclick={reuse} />
          <IconButton icon={Pencil} label="Edit" shortcut="e" disabled={!images.models?.edit.length} onclick={edit} />
          <Menu>
            {#snippet trigger({ props })}
              <IconButton {...props} icon={Maximize} label="Upscale" disabled={!images.models?.upscale.length} />
            {/snippet}
            {#each images.models?.upscale ?? [] as model (model)}
              <MenuItem label={model} onSelect={() => upscale(model)} />
            {/each}
          </Menu>
          <IconButton
            icon={Download}
            label="Download"
            shortcut="d"
            onclick={() => item && download(url, item.job.id, item.index)}
          />
          <IconButton icon={Trash} label="Delete" shortcut="backspace" onclick={remove} />
        </Toolbar>
      </header>

      <div
        role="presentation"
        class="relative flex min-h-0 flex-1 touch-pan-y items-center justify-center px-gutter md:px-16"
        {onpointerdown}
        {onpointerup}
      >
        {#if item}
          {#key url}
            <img
              src={url}
              alt={job?.prompt ?? ""}
              width={job?.width || undefined}
              height={job?.height || undefined}
              class="max-h-full max-w-full rounded-md object-contain select-none"
              draggable="false"
            />
          {/key}
        {/if}
        {#if position > 0}
          <IconButton
            icon={ChevronLeft}
            label="Previous"
            shortcut="left"
            variant="secondary"
            class="absolute left-4 rounded-full max-md:hidden"
            onclick={() => go(-1)}
          />
        {/if}
        {#if position < images.images.length - 1}
          <IconButton
            icon={ChevronRight}
            label="Next"
            shortcut="right"
            variant="secondary"
            class="absolute right-4 rounded-full max-md:hidden"
            onclick={() => go(1)}
          />
        {/if}
      </div>

      <footer class="mx-auto flex w-full max-w-column shrink-0 flex-col gap-1 px-gutter pt-3 pb-4 text-center">
        {#if job?.prompt}<p class="line-clamp-3 text-base text-fg">{job.prompt}</p>{/if}
        <p class="text-sm text-fg-subtle">{meta}</p>
      </footer>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>
