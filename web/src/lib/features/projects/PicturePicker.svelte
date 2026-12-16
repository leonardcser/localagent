<script lang="ts">
import ImageIcon from "@lucide/svelte/icons/image";
import ImageUp from "@lucide/svelte/icons/image-up";
import Trash2 from "@lucide/svelte/icons/trash-2";
import { siteIcon } from "#lib/api/links.ts";
import { type Picture, projectImage } from "#lib/api/projects.ts";
import type { Link, Project } from "#lib/api/types.ts";
import { linkTitle } from "#lib/domain/links.ts";
import Button from "#lib/ui/Button.svelte";
import Menu from "#lib/ui/Menu.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import MenuSeparator from "#lib/ui/MenuSeparator.svelte";
import { shrink } from "./picture.ts";

// What a project shows instead of its icon: an uploaded picture or one of
// its links' site icons. `picture` stays undefined until something is chosen.
let {
  project,
  links = [],
  picture = $bindable(),
}: {
  project?: Project;
  /** The project's links, whose sites' icons can be used. */
  links?: Link[];
  picture?: Picture;
} = $props();

let input = $state<HTMLInputElement>();
let upload = $state<string>();

let src = $derived(
  picture === undefined
    ? project?.image
      ? projectImage(project)
      : undefined
    : picture === null
      ? undefined
      : "site" in picture
        ? siteIcon(picture.site)
        : upload,
);

$effect(() => {
  if (!picture || !("file" in picture)) return;
  const url = URL.createObjectURL(picture.file);
  upload = url;
  return () => URL.revokeObjectURL(url);
});

async function pick(e: Event & { currentTarget: HTMLInputElement }) {
  const file = e.currentTarget.files?.[0];
  e.currentTarget.value = "";
  if (file) picture = { file: await shrink(file) };
}
</script>

<div class="flex min-h-11 items-center gap-3">
  <span aria-hidden="true" class="grid size-10 shrink-0 place-items-center rounded-full bg-fill">
    {#if src}
      <img {src} alt="" class="size-6 rounded-[22%] object-cover" />
    {:else}
      <ImageIcon class="size-5 text-fg-subtle" strokeWidth={1.75} />
    {/if}
  </span>
  <span class="min-w-0 flex-1">
    <span class="block font-medium">Picture</span>
    <span class="block text-sm text-fg-subtle">{src ? "Shown instead of the icon" : "A logo or a site's icon"}</span>
  </span>
  <Menu>
    {#snippet trigger({ props })}
      <Button {...props} size="sm">{src ? "Change" : "Choose"}</Button>
    {/snippet}
    <MenuItem icon={ImageUp} label="Upload a picture…" onSelect={() => input?.click()} />
    {#if links.length}
      <MenuSeparator />
      {#each links as link (link.id)}
        <MenuItem label="Icon of {linkTitle(link)}" onSelect={() => (picture = { site: link.url })} />
      {/each}
    {/if}
    {#if src}
      <MenuSeparator />
      <MenuItem icon={Trash2} label="Remove picture" onSelect={() => (picture = null)} />
    {/if}
  </Menu>
  <input bind:this={input} type="file" accept="image/png,image/jpeg,image/gif,image/webp,image/x-icon,.ico" class="hidden" onchange={pick} />
</div>
