<script lang="ts">
import Check from "@lucide/svelte/icons/check";
import { AREA_HUES, markColor } from "#lib/features/areas/areaColor.ts";

let {
  value = $bindable(),
}: {
  value?: number;
} = $props();

// The accent's blue first: the color of calendars without one.
const hues = [{ hue: 258, name: "Accent" }, ...AREA_HUES];
</script>

<div role="radiogroup" aria-label="Color" class="flex flex-wrap gap-1.5">
  {#each hues as { hue, name } (hue)}
    {@const checked = (value ?? 258) === hue}
    <button
      type="button"
      role="radio"
      aria-checked={checked}
      aria-label={name}
      class="grid size-7 place-items-center rounded-full outline-none focus-visible:ring-2 focus-visible:ring-accent focus-visible:ring-offset-2 focus-visible:ring-offset-raised"
      style:background={markColor(hue)}
      onclick={() => (value = hue)}
    >
      {#if checked}<Check class="size-4 text-bg" strokeWidth={3} />{/if}
    </button>
  {/each}
</div>
