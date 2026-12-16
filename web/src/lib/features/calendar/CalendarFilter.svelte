<script lang="ts">
import { goto } from "$app/navigation";
import Check from "@lucide/svelte/icons/check";
import ListFilter from "@lucide/svelte/icons/list-filter";
import Settings from "@lucide/svelte/icons/settings";
import type { Tag } from "#lib/api/types.ts";
import { markColor } from "#lib/features/areas/areaColor.ts";
import { calendars } from "#lib/stores/calendars.svelte.ts";
import { entries } from "#lib/stores/entries.svelte.ts";
import IconButton from "#lib/ui/IconButton.svelte";
import OptionItem from "#lib/ui/OptionItem.svelte";
import Popover from "#lib/ui/Popover.svelte";
import Select from "#lib/ui/Select.svelte";
import { calendar } from "./calendar.svelte.ts";
import { calendarHue } from "./calendarColor.ts";
import {
  type CalendarFilter,
  defaultFilter,
  isDefaultFilter,
} from "./filter.ts";

let { areas }: { areas: Tag[] } = $props();
let open = $state(false);
let f = $derived(calendar.filter);
let narrowed = $derived(
  !isDefaultFilter(f) || calendars.list.some((c) => !c.visible),
);

const kinds: { key: keyof CalendarFilter; label: string }[] = [
  { key: "events", label: "Events" },
  { key: "tasks", label: "Tasks and their blocks" },
  { key: "habits", label: "Habit blocks" },
  { key: "sessions", label: "Time worked" },
  { key: "done", label: "Done and cancelled" },
];

function set(patch: Partial<CalendarFilter>) {
  calendar.filter = { ...f, ...patch };
}

async function showCalendar(id: string, visible: boolean) {
  if (await calendars.update(id, { visible })) void entries.refresh();
}
</script>

{#snippet box(label: string, checked: boolean, color: string, onclick: () => void, hint = "", failed = false)}
  <button type="button" role="menuitemcheckbox" aria-checked={checked} {onclick}
    class="flex h-ctl-sm w-full items-center gap-2 rounded-sm px-2 text-left text-base outline-none hover:bg-selected focus-visible:bg-selected touch:h-ctl-md">
    <span class="grid size-4 shrink-0 place-items-center rounded-[4px] border-[1.5px]" style:border-color={color} style:background={checked ? color : undefined}>
      {#if checked}<Check class="size-3 text-bg" strokeWidth={3} />{/if}
    </span>
    <span class="min-w-0 flex-1 truncate">{label}</span>
    {#if hint}<span class="shrink-0 text-sm {failed ? 'text-danger' : 'text-fg-subtle'}">{hint}</span>{/if}
  </button>
{/snippet}

{#snippet heading(text: string)}
  <p class="px-2 pt-2 pb-1 text-xs font-medium text-fg-subtle">{text}</p>
{/snippet}

<!-- Everything that decides what the calendar draws, in one place. -->
<Popover bind:open align="end" class="p-1.5">
  {#snippet trigger({ props })}
    <IconButton {...props} icon={ListFilter} label="Filter" pressed={narrowed} />
  {/snippet}
  <div class="flex max-h-[70vh] w-64 flex-col overflow-y-auto">
    {@render heading("Show")}
    {#each kinds as k (k.key)}
      {@render box(k.label, !!f[k.key], "var(--color-accent)", () => set({ [k.key]: !f[k.key] }))}
    {/each}

    {#if f.tasks}
      {@render heading("Tasks")}
      {@render box("High priority only", f.high, "var(--color-accent)", () => set({ high: !f.high }))}
      {#if areas.length}
        <label class="flex h-ctl-sm items-center gap-2 px-2 touch:h-ctl-md">
          <span class="text-base">Area</span>
          <Select size="sm" class="ml-auto w-36" bind:value={() => f.area ?? "*", (v) => set({ area: v === "*" ? null : v })}>
            <option value="*">All areas</option>
            <option value="">No area</option>
            {#each areas as a (a.id)}<option value={a.id}>{a.name}</option>{/each}
          </Select>
        </label>
      {/if}
    {/if}

    {#if calendars.list.length}
      {@render heading("Calendars")}
      {#each calendars.list as c (c.id)}
        {@render box(c.name, c.visible, markColor(calendarHue(c)), () => showCalendar(c.id, !c.visible), c.syncError ? "Sync failed" : c.source === "local" ? "" : "Read-only", !!c.syncError)}
      {/each}
    {/if}

    <div class="mt-1 border-t border-border pt-1">
      {#if !isDefaultFilter(f)}
        <OptionItem label="Reset filters" onclick={() => (calendar.filter = { ...defaultFilter })} />
      {/if}
      <OptionItem icon={Settings} label="Manage calendars" onclick={() => { open = false; void goto("/settings/calendars"); }} />
    </div>
  </div>
</Popover>
