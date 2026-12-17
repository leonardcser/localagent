<script lang="ts">
import ArrowUpRight from "@lucide/svelte/icons/arrow-up-right";
import Check from "@lucide/svelte/icons/check";
import Copy from "@lucide/svelte/icons/copy";
import PanelRight from "@lucide/svelte/icons/panel-right";
import RotateCcw from "@lucide/svelte/icons/rotate-ccw";
import Trash2 from "@lucide/svelte/icons/trash-2";
import { goto } from "$app/navigation";
import { projectHref } from "#lib/domain/projects.ts";
import { toggleDone } from "#lib/features/tasks/actions.ts";
import MenuItem from "#lib/ui/MenuItem.svelte";
import MenuSeparator from "#lib/ui/MenuSeparator.svelte";
import {
  calendar,
  duplicateOccurrence,
  openTask,
  removeOccurrence,
} from "./calendar.svelte.ts";
import type { EntryItem } from "./items.ts";

let { item }: { item: EntryItem } = $props();

let { task, habit, project } = $derived(item);
</script>

<!-- Actions on an event or a time block. -->
<MenuItem icon={PanelRight} label="Open" onSelect={() => calendar.selectEntry(item.occurrence)} />
{#if task}
  <MenuItem icon={ArrowUpRight} label="Open task" onSelect={() => openTask(task.id)} />
  <MenuItem icon={item.done ? RotateCcw : Check} label={item.done ? "Reopen task" : "Complete task"} onSelect={() => toggleDone([task.id])} />
{:else if habit}
  <MenuItem icon={ArrowUpRight} label="Open habits" onSelect={() => void goto("/habits")} />
{:else if project}
  <MenuItem icon={ArrowUpRight} label="Open project" onSelect={() => void goto(projectHref(project.id))} />
{/if}
{#if item.editable}
  <MenuSeparator />
  <MenuItem icon={Copy} label="Duplicate" onSelect={() => duplicateOccurrence(item)} />
  <MenuItem icon={Trash2} label="Delete" danger onSelect={() => void removeOccurrence(item)} />
{/if}
