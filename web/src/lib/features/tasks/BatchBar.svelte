<script lang="ts">
import Ban from "@lucide/svelte/icons/ban";
import CalendarIcon from "@lucide/svelte/icons/calendar";
import Check from "@lucide/svelte/icons/check";
import CircleDot from "@lucide/svelte/icons/circle-dot";
import Flag from "@lucide/svelte/icons/flag";
import TagIcon from "@lucide/svelte/icons/tag";
import Trash2 from "@lucide/svelte/icons/trash-2";
import X from "@lucide/svelte/icons/x";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import IconButton from "#lib/ui/IconButton.svelte";
import Popover from "#lib/ui/Popover.svelte";
import Toolbar from "#lib/ui/Toolbar.svelte";
import {
  cancel,
  remove,
  setDue,
  setPriority,
  setStatus,
  toggleDone,
  toggleTag,
} from "./actions.ts";
import { priorities, priorityLabels } from "#lib/domain/priority.ts";
import Menu from "#lib/ui/Menu.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import DatePicker from "./DatePicker.svelte";
import TagPicker from "./TagPicker.svelte";
import { taskUi } from "./taskUi.svelte.ts";

let ids = $derived([...taskUi.selected].filter((id) => tasks.byId.has(id)));
let list = $derived(ids.map((id) => tasks.byId.get(id)).filter((t) => !!t));
let commonTags = $derived(
  [...new Set(list.flatMap((t) => t.tagIds))].filter((id) =>
    list.every((t) => t.tagIds.includes(id)),
  ),
);
let dateOpen = $state(false);
let tagsOpen = $state(false);
</script>

<!-- Batch actions for a multi-selection, floating above the list. -->
{#if ids.length > 1}
  <div
    class="pointer-events-none fixed inset-x-0 bottom-[calc(env(safe-area-inset-bottom)+4.25rem)] z-30 flex justify-center px-4 md:bottom-6"
  >
    <Toolbar
      label="Selected tasks"
      class="pointer-events-auto rounded-lg bg-raised p-1 shadow-float animate-[rise-in_160ms_var(--ease-out)]"
    >
      <span class="px-2 text-base font-medium tabular-nums">{ids.length} selected</span>
      <IconButton icon={Check} label="Complete" shortcut="mod+enter" onclick={() => toggleDone(ids)} />
      <Popover bind:open={dateOpen} align="center" class="p-2">
        {#snippet trigger({ props })}
          <IconButton {...props} icon={CalendarIcon} label="Schedule" />
        {/snippet}
        <DatePicker
          onchange={(day) => {
            void setDue(ids, day);
            dateOpen = false;
          }}
        />
      </Popover>
      <Menu align="center">
        {#snippet trigger({ props })}
          <IconButton {...props} icon={Flag} label="Priority" />
        {/snippet}
        {#each priorities as p (p)}
          <MenuItem label={priorityLabels[p]} onSelect={() => setPriority(ids, p)} />
        {/each}
      </Menu>
      <IconButton icon={CircleDot} label="Mark in progress" shortcut="s" onclick={() => setStatus(ids, "doing")} />
      <IconButton icon={Ban} label="Cancel" onclick={() => cancel(ids)} />
      <Popover bind:open={tagsOpen} align="center" class="p-2">
        {#snippet trigger({ props })}
          <IconButton {...props} icon={TagIcon} label="Tags" />
        {/snippet}
        <TagPicker selected={commonTags} ontoggle={(id) => toggleTag(ids, id)} />
      </Popover>
      <IconButton
        icon={Trash2}
        label="Delete"
        shortcut="mod+backspace"
        onclick={() => {
          remove(ids);
          taskUi.clear();
        }}
      />
      <span class="mx-0.5 h-4 w-px bg-border" aria-hidden="true"></span>
      <IconButton icon={X} label="Clear selection" shortcut="esc" onclick={() => taskUi.clear()} />
    </Toolbar>
  </div>
{/if}
