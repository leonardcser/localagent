<script lang="ts">
import Check from "@lucide/svelte/icons/check";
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
import MenuItem from "#lib/ui/MenuItem.svelte";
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

const item =
  "flex h-ctl-sm select-none items-center gap-2 rounded-sm px-2 text-base text-fg outline-none data-[highlighted]:bg-selected touch:h-ctl-md";
const heading = "px-2 pt-1.5 pb-1 text-xs font-medium text-fg-subtle";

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

{#snippet mark(checked: boolean)}
  <Check class={["size-icon shrink-0 text-accent", !checked && "invisible"]} strokeWidth={2} />
{/snippet}

{#snippet choice(value: string, label: string)}
  <DropdownMenu.RadioItem {value} class={item}>
    {#snippet children({ checked })}
      {@render mark(checked)}
      <span class="flex-1">{label}</span>
    {/snippet}
  </DropdownMenu.RadioItem>
{/snippet}

{#snippet areaItem(area: Tag | string | null, label: string)}
  <DropdownMenu.RadioItem value={area === null ? "*" : typeof area === "string" ? area : area.id} class={item}>
    {#snippet children({ checked })}
      {@render mark(checked)}
      {#if area && typeof area !== "string"}<span class="size-2 shrink-0 rounded-full" style:background={markColor(areaHue(area))}></span>{/if}
      <span class="min-w-0 flex-1 truncate">{label}</span>
    {/snippet}
  </DropdownMenu.RadioItem>
{/snippet}

<Menu>
  {#snippet trigger({ props })}
    <IconButton {...props} icon={ListFilter} label="Group, sort and filter" pressed={!isDefaultView(value, defaults)} />
  {/snippet}
  {#if groupings.length}
    <MenuSub label="Group by" hint={groupingLabels[value.group]}>
      <DropdownMenu.RadioGroup value={value.group} onValueChange={(v) => set({ group: v as TaskGrouping })}>
        {#each groupings as group (group)}{@render choice(group, groupingLabels[group])}{/each}
      </DropdownMenu.RadioGroup>
    </MenuSub>
  {/if}
  {#if sorts}
    <MenuSub label="Sort by" hint={sortLabels[value.sort]}>
      <DropdownMenu.RadioGroup value={value.sort} onValueChange={(v) => set({ sort: v as TaskSort })}>
        {#each Object.entries(sortLabels) as [sort, label] (sort)}{@render choice(sort, label)}{/each}
      </DropdownMenu.RadioGroup>
    </MenuSub>
    <MenuSeparator />
  {/if}
  <DropdownMenu.Group>
    <DropdownMenu.GroupHeading class={heading}>Show</DropdownMenu.GroupHeading>
    <DropdownMenu.CheckboxItem
      checked={value.high}
      onCheckedChange={(high) => set({ high })}
      closeOnSelect={false}
      class={item}
    >
      {#snippet children({ checked })}
        <span class="flex-1">High priority only</span>
        {@render mark(checked)}
      {/snippet}
    </DropdownMenu.CheckboxItem>
    {#if areas.length}
      <MenuSub label="Area" hint={areaLabel}>
        <DropdownMenu.RadioGroup
          value={value.area ?? "*"}
          onValueChange={(v) => set({ area: v === "*" ? null : v })}
        >
          {@render areaItem(null, "All areas")}
          {@render areaItem("", "No area")}
          {#each areas as area (area.id)}
            {@render areaItem(area, area.name)}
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
