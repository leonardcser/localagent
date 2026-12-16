<script lang="ts">
import Check from "@lucide/svelte/icons/check";
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import { markColor } from "#lib/features/areas/areaColor.ts";
import IconBadge from "./IconBadge.svelte";
import { LOOK_HUES, lookColor, icons, type Look } from "./icons.ts";

let { icon = $bindable(), hue = $bindable(), negative }: Look = $props();
let expanded = $state(false);
let name = $derived(LOOK_HUES.find((c) => c.hue === hue)?.name);
</script>

<div>
  <button type="button" class="flex min-h-11 w-full items-center gap-3 rounded-lg text-left hover:bg-hover" aria-expanded={expanded} onclick={() => expanded = !expanded}>
    <IconBadge look={{icon, negative, hue}} />
    <span class="flex-1 font-medium">Icon &amp; color</span>
    <span class="text-sm text-fg-muted">{hue == null ? 'Automatic' : name ?? 'Custom'}</span>
    <ChevronDown class="size-4 text-fg-muted transition-transform {expanded ? 'rotate-180' : ''}" />
  </button>
  {#if expanded}
    <div role="group" aria-label="Icon" class="mt-2 grid grid-cols-7">
      {#each icons as option (option.name)}
        <button type="button" aria-label="{option.name} icon" aria-pressed={icon === option.name} class="grid h-11 place-items-center rounded-lg hover:bg-hover" onclick={() => icon = option.name}>
          <span class="grid size-9 place-items-center rounded-full {icon === option.name ? 'bg-current/12 ring-2' : ''}" style:color={lookColor({icon:option.name, negative, hue})}>
            <option.icon class="size-5" />
          </span>
        </button>
      {/each}
    </div>
    <div class="mt-2 flex items-center justify-between border-t border-border pt-1">
      <span class="text-sm font-medium">Color</span>
      <button type="button" aria-pressed={hue == null} class="flex h-11 items-center gap-1 rounded-md px-2 text-sm text-fg-muted hover:bg-hover aria-pressed:text-fg" onclick={() => hue = undefined}>
        {#if hue == null}<Check class="size-4" />{/if}Automatic
      </button>
    </div>
    <div role="group" aria-label="Color" class="grid grid-cols-7">
      {#each LOOK_HUES as color (color.hue)}
        <button type="button" aria-label={color.name} aria-pressed={hue === color.hue} class="grid h-11 place-items-center rounded-lg hover:bg-hover" onclick={() => hue = color.hue}>
          <span class="grid size-6 place-items-center rounded-full bg-current" style:color={markColor(color.hue)}>
            {#if hue === color.hue}<Check class="size-4 text-accent-fg" strokeWidth={3} />{/if}
          </span>
        </button>
      {/each}
    </div>
  {/if}
</div>
