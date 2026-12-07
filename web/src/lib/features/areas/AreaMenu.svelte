<script lang="ts">
import Pencil from "@lucide/svelte/icons/pencil";
import Trash from "@lucide/svelte/icons/trash-2";
import { DropdownMenu } from "bits-ui";
import type { Snippet } from "svelte";
import { tagPath } from "#lib/domain/tags.ts";
import { areas } from "#lib/stores/areas.svelte.ts";
import { cn } from "#lib/ui/cn.ts";
import ContextMenu from "#lib/ui/ContextMenu.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import MenuSeparator from "#lib/ui/MenuSeparator.svelte";
import { AREA_HUES, areaHue, defaultHue, markColor } from "./areaColor.ts";

// Right click on an area: rename it, pick the color of a top-level area
// (nested areas share their area's color), or delete it.
let {
  tag,
  onrename,
  children,
}: {
  tag: string;
  /** Starts renaming in place; omitted where there is no room for it. */
  onrename?: () => void;
  children: Snippet;
} = $props();

let area = $derived(tagPath(tag)[0]);
let topLevel = $derived(area === tag);
let current = $derived(areaHue(area));

function pick(hue: number) {
  void areas.setHue(area, hue === defaultHue(area) ? null : hue);
}
</script>

{#snippet menu()}
  {#if onrename}
    <MenuItem icon={Pencil} label="Rename" onSelect={onrename} />
  {/if}
  {#if topLevel}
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
  <MenuItem icon={Trash} label="Delete" danger onSelect={() => areas.remove(tag)} />
{/snippet}

<ContextMenu {menu}>{@render children()}</ContextMenu>
