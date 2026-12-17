<script lang="ts">
import Check from "@lucide/svelte/icons/check";
import Palette from "@lucide/svelte/icons/palette";
import Settings2 from "@lucide/svelte/icons/settings-2";
import { DropdownMenu } from "bits-ui";
import { goto } from "$app/navigation";
import { priorities, priorityLabels } from "#lib/domain/priority.ts";
import { markColor } from "#lib/features/areas/areaColor.ts";
import IconButton from "#lib/ui/IconButton.svelte";
import Menu from "#lib/ui/Menu.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import MenuSeparator from "#lib/ui/MenuSeparator.svelte";
import { calendar } from "./calendar.svelte.ts";
import { parseColoring, priorityHues, taskColorings } from "./calendarColor.ts";
</script>

<!-- How the calendar colors what it draws. -->
<Menu>
  {#snippet trigger({ props })}
    <IconButton {...props} icon={Settings2} label="Colors" />
  {/snippet}
  <DropdownMenu.RadioGroup bind:value={() => calendar.coloring, (v) => (calendar.coloring = parseColoring(v))}>
    <DropdownMenu.GroupHeading class="px-2 pt-1.5 pb-1 text-xs font-medium text-fg-subtle">Color tasks by</DropdownMenu.GroupHeading>
    {#each taskColorings as c (c.value)}
      <DropdownMenu.RadioItem value={c.value} closeOnSelect={false}
        class="flex h-ctl-sm select-none items-center gap-2 rounded-sm px-2 text-base text-fg outline-none data-[highlighted]:bg-selected touch:h-ctl-md">
        {#snippet children({ checked })}
          <Check class={["size-icon shrink-0 text-accent", !checked && "invisible"]} strokeWidth={2} />
          <span class="flex-1">{c.label}</span>
          {#if c.value === "priority"}
            <span class="flex gap-1" aria-hidden="true">
              {#each priorities as p (p)}
                {@const hue = priorityHues[p]}
                {#if hue !== undefined}<span class="size-2 rounded-full" title={priorityLabels[p]} style:background={markColor(hue)}></span>{/if}
              {/each}
            </span>
          {/if}
        {/snippet}
      </DropdownMenu.RadioItem>
    {/each}
  </DropdownMenu.RadioGroup>
  <MenuSeparator />
  <MenuItem icon={Palette} label="Calendar colors" onSelect={() => void goto("/settings/calendars")} />
</Menu>
