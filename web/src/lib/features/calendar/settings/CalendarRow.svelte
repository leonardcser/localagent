<script lang="ts">
import Ellipsis from "@lucide/svelte/icons/ellipsis";
import Eye from "@lucide/svelte/icons/eye";
import EyeOff from "@lucide/svelte/icons/eye-off";
import Pencil from "@lucide/svelte/icons/pencil";
import RefreshCw from "@lucide/svelte/icons/refresh-cw";
import Trash2 from "@lucide/svelte/icons/trash-2";
import type { Calendar } from "#lib/api/types.ts";
import { markColor } from "#lib/features/areas/areaColor.ts";
import { calendars } from "#lib/stores/calendars.svelte.ts";
import { entries } from "#lib/stores/entries.svelte.ts";
import IconButton from "#lib/ui/IconButton.svelte";
import ListRow from "#lib/ui/ListRow.svelte";
import Menu from "#lib/ui/Menu.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import MenuSeparator from "#lib/ui/MenuSeparator.svelte";
import { calendarHue } from "../calendarColor.ts";
import { hostOf, syncStatus } from "./sync.ts";

let {
  calendar: c,
  now,
  onedit,
  ondelete,
}: {
  calendar: Calendar;
  now: number;
  onedit: () => void;
  ondelete: () => void;
} = $props();

let syncing = $state(false);
let detail = $derived(
  [
    c.source === "ics" && hostOf(c.url),
    syncing ? "Syncing…" : syncStatus(c, now),
  ]
    .filter(Boolean)
    .join(" · "),
);
let last = $derived(c.source === "local" && calendars.local.length === 1);

async function toggle() {
  if (await calendars.update(c.id, { visible: !c.visible }))
    void entries.refresh();
}

async function sync() {
  syncing = true;
  await calendars.sync(c.id);
  syncing = false;
  void entries.refresh();
}
</script>

{#snippet status()}
  <span class="truncate {c.syncError ? 'text-danger' : 'text-fg-muted'}" title={c.syncError}>{detail}</span>
{/snippet}

<ListRow muted={!c.visible} class="py-2" meta={c.source === "local" ? undefined : status}>
  {#snippet leading()}
    <span class="size-3 shrink-0 rounded-full" style:background={markColor(calendarHue(c))}></span>
  {/snippet}
  {c.name}
  {#snippet trailing()}
    {#if c.source !== "local"}
      <IconButton icon={RefreshCw} label="Sync {c.name} now" disabled={syncing} class={syncing ? "[&_svg]:animate-spin" : undefined} onclick={sync} />
    {/if}
    <IconButton icon={c.visible ? Eye : EyeOff} label={c.visible ? `Hide ${c.name}` : `Show ${c.name}`} pressed={!c.visible} onclick={toggle} />
    <Menu>
      {#snippet trigger({ props })}<IconButton {...props} icon={Ellipsis} label="More for {c.name}" />{/snippet}
      <MenuItem icon={Pencil} label="Rename or recolor" onSelect={onedit} />
      <MenuSeparator />
      <MenuItem icon={Trash2} label={c.source === "local" ? "Delete calendar" : "Remove calendar"} danger disabled={last} onSelect={ondelete} />
    </Menu>
  {/snippet}
</ListRow>
