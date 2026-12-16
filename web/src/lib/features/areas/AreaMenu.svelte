<script lang="ts">
import ArrowDown from "@lucide/svelte/icons/arrow-down";
import ArrowUp from "@lucide/svelte/icons/arrow-up";
import FolderInput from "@lucide/svelte/icons/folder-input";
import Pencil from "@lucide/svelte/icons/pencil";
import Trash from "@lucide/svelte/icons/trash-2";
import { DropdownMenu } from "bits-ui";
import type { Snippet } from "svelte";
import type { Tag } from "#lib/api/types.ts";
import { SEPARATOR } from "#lib/domain/tags.ts";
import { tags } from "#lib/stores/tags.svelte.ts";
import { cn } from "#lib/ui/cn.ts";
import ContextMenu from "#lib/ui/ContextMenu.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import MenuSeparator from "#lib/ui/MenuSeparator.svelte";
import MenuSub from "#lib/ui/MenuSub.svelte";
import { deleteTag, nest, parentsFor, shift, siblings } from "./actions.ts";
import { AREA_HUES, areaHue, defaultHue, markColor } from "./areaColor.ts";

// Right click on a tag: rename it, pick the color of an area (nested tags
// share their area's color), reorder or nest it, or delete it.
let {
  tag,
  onrename,
  children,
}: {
  tag: Tag;
  /** Starts renaming in place; omitted where there is no room for it. */
  onrename?: () => void;
  children: Snippet;
} = $props();

let current = $derived(areaHue(tag));
let order = $derived(siblings(tag));
let index = $derived(order.findIndex((t) => t.id === tag.id));
let parents = $derived(parentsFor(tag));

/** Picking the color an area gets from its name keeps it following the name. */
function pick(hue: number) {
  void tags.update(tag.id, { hue: hue === defaultHue(tag.name) ? null : hue });
}
</script>

{#snippet menu()}
  {#if onrename}
    <MenuItem icon={Pencil} label="Rename" onSelect={onrename} />
  {/if}
  {#if !tag.parentId}
    {#if onrename}<MenuSeparator />{/if}
    <DropdownMenu.RadioGroup
      aria-label="Color"
      value={String(current)}
      onValueChange={(v) => pick(Number(v))}
      class="grid grid-cols-6 gap-1 p-1"
    >
      {#each AREA_HUES as { hue, name } (hue)}
        <DropdownMenu.RadioItem
          value={String(hue)}
          aria-label={name}
          class="flex size-7 items-center justify-center rounded-sm outline-none data-[highlighted]:bg-selected"
        >
          {#snippet children({ checked })}
            <span
              class={cn("size-4 rounded-full", checked && "ring-2 ring-offset-2 ring-offset-raised")}
              style:background={markColor(hue)}
              style:--tw-ring-color={markColor(hue)}
            ></span>
          {/snippet}
        </DropdownMenu.RadioItem>
      {/each}
    </DropdownMenu.RadioGroup>
  {/if}
  <MenuSeparator />
  {#if index > 0}
    <MenuItem icon={ArrowUp} label="Move up" onSelect={() => shift(tag, -1)} />
  {/if}
  {#if index < order.length - 1}
    <MenuItem icon={ArrowDown} label="Move down" onSelect={() => shift(tag, 1)} />
  {/if}
  {#if tag.parentId || parents.length}
    <MenuSub label="Move to" icon={FolderInput} class="max-h-80 overflow-y-auto">
      {#if tag.parentId}
        <MenuItem label="Top level" onSelect={() => nest(tag, undefined)} />
        {#if parents.length}<MenuSeparator />{/if}
      {/if}
      {#each parents as parent (parent.id)}
        <MenuItem label={tags.path(parent.id).replaceAll(SEPARATOR, " / ")} onSelect={() => nest(tag, parent.id)} />
      {/each}
    </MenuSub>
  {/if}
  <MenuSeparator />
  <MenuItem icon={Trash} label="Delete" danger onSelect={() => deleteTag(tag)} />
{/snippet}

<ContextMenu {menu}>{@render children()}</ContextMenu>
