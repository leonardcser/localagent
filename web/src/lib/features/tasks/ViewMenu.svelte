<script lang="ts">
import ListFilter from "@lucide/svelte/icons/list-filter";
import { DropdownMenu } from "bits-ui";
import type { Tag } from "#lib/api/types.ts";
import {
  defaultView,
  groupingLabels,
  isDefaultView,
  sortLabels,
  type TaskSort,
  type ViewOptions,
} from "#lib/domain/taskView.ts";
import type { TaskGrouping } from "#lib/domain/taskQuery.ts";
import { areaHue, markColor } from "#lib/features/areas/areaColor.ts";
import IconButton from "#lib/ui/IconButton.svelte";
import Menu from "#lib/ui/Menu.svelte";
import { menuHeading } from "#lib/ui/menu.ts";
import MenuCheckItem from "#lib/ui/MenuCheckItem.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import MenuRadioItem from "#lib/ui/MenuRadioItem.svelte";
import MenuSeparator from "#lib/ui/MenuSeparator.svelte";
import MenuSub from "#lib/ui/MenuSub.svelte";

let {
  value = $bindable(),
  defaults = defaultView,
  areas = [],
  groupings = [],
  sorts = true,
}: {
  value: ViewOptions;
  /** What the page shows before any choice, and after Reset. */
  defaults?: ViewOptions;
  /** Areas to filter by; none hides the area filter (an area page). */
  areas?: Tag[];
  /** Groupings to choose from; none where the groups are fixed (days). */
  groupings?: TaskGrouping[];
  /** Offers the sort (not where the order is fixed, such as the Logbook). */
  sorts?: boolean;
} = $props();

let areaLabel = $derived(
  value.area === null
    ? "All"
    : value.area === ""
      ? "None"
      : (areas.find((a) => a.id === value.area)?.name ?? "All"),
);

function set(patch: Partial<ViewOptions>) {
  value = { ...value, ...patch };
}
</script>

<Menu>
  {#snippet trigger({ props })}
    <IconButton {...props} icon={ListFilter} label="Group, sort and filter" pressed={!isDefaultView(value, defaults)} />
  {/snippet}
  {#if groupings.length}
    <MenuSub label="Group by" hint={groupingLabels[value.group]}>
      <DropdownMenu.RadioGroup value={value.group} onValueChange={(v) => set({ group: v as TaskGrouping })}>
        {#each groupings as group (group)}<MenuRadioItem value={group} label={groupingLabels[group]} />{/each}
      </DropdownMenu.RadioGroup>
    </MenuSub>
  {/if}
  {#if sorts}
    <MenuSub label="Sort by" hint={sortLabels[value.sort]}>
      <DropdownMenu.RadioGroup value={value.sort} onValueChange={(v) => set({ sort: v as TaskSort })}>
        {#each Object.entries(sortLabels) as [sort, label] (sort)}<MenuRadioItem value={sort} {label} />{/each}
      </DropdownMenu.RadioGroup>
    </MenuSub>
    <MenuSeparator />
  {/if}
  <DropdownMenu.Group>
    <DropdownMenu.GroupHeading class={menuHeading}>Show</DropdownMenu.GroupHeading>
    <MenuCheckItem label="High priority only" checked={value.high} closeOnSelect={false} onSelect={() => set({ high: !value.high })} />
    {#if areas.length}
      <MenuSub label="Area" hint={areaLabel}>
        <DropdownMenu.RadioGroup
          value={value.area ?? "*"}
          onValueChange={(v) => set({ area: v === "*" ? null : v })}
        >
          <MenuRadioItem value="*" label="All areas" />
          <MenuRadioItem value="" label="No area" />
          {#each areas as area (area.id)}
            <MenuRadioItem value={area.id} label={area.name}>
              {#snippet leading()}<span class="size-2 shrink-0 rounded-full" style:background={markColor(areaHue(area))}></span>{/snippet}
            </MenuRadioItem>
          {/each}
        </DropdownMenu.RadioGroup>
      </MenuSub>
    {/if}
  </DropdownMenu.Group>
  {#if !isDefaultView(value, defaults)}
    <MenuSeparator />
    <MenuItem label="Reset" onSelect={() => (value = { ...defaults })} />
  {/if}
</Menu>
