<script lang="ts">
import Palette from "@lucide/svelte/icons/palette";
import Settings2 from "@lucide/svelte/icons/settings-2";
import { DropdownMenu } from "bits-ui";
import { goto } from "$app/navigation";
import { priorities, priorityLabels } from "#lib/domain/priority.ts";
import { markColor } from "#lib/features/areas/areaColor.ts";
import IconButton from "#lib/ui/IconButton.svelte";
import Menu from "#lib/ui/Menu.svelte";
import { menuHeading } from "#lib/ui/menu.ts";
import MenuItem from "#lib/ui/MenuItem.svelte";
import MenuRadioItem from "#lib/ui/MenuRadioItem.svelte";
import MenuSeparator from "#lib/ui/MenuSeparator.svelte";
import { calendar } from "./calendar.svelte.ts";
import { parseColoring, priorityHues, taskColorings } from "./calendarColor.ts";
</script>

{#snippet legend()}
  <span class="flex gap-1" aria-hidden="true">
    {#each priorities as p (p)}
      {@const hue = priorityHues[p]}
      {#if hue !== undefined}<span class="size-2 rounded-full" title={priorityLabels[p]} style:background={markColor(hue)}></span>{/if}
    {/each}
  </span>
{/snippet}

<!-- How the calendar colors what it draws. -->
<Menu>
  {#snippet trigger({ props })}
    <IconButton {...props} icon={Settings2} label="Colors" />
  {/snippet}
  <DropdownMenu.RadioGroup bind:value={() => calendar.coloring, (v) => (calendar.coloring = parseColoring(v))}>
    <DropdownMenu.GroupHeading class={menuHeading}>Color tasks by</DropdownMenu.GroupHeading>
    {#each taskColorings as c (c.value)}
      <MenuRadioItem value={c.value} label={c.label} closeOnSelect={false} trailing={c.value === "priority" ? legend : undefined} />
    {/each}
  </DropdownMenu.RadioGroup>
  <MenuSeparator />
  <MenuItem icon={Palette} label="Calendar colors" onSelect={() => void goto("/settings/calendars")} />
</Menu>
