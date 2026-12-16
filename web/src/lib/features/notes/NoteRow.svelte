<script lang="ts">
import Ellipsis from "@lucide/svelte/icons/ellipsis";
import FolderKanban from "@lucide/svelte/icons/folder-kanban";
import Pencil from "@lucide/svelte/icons/pencil";
import SquareCheck from "@lucide/svelte/icons/square-check";
import StickyNote from "@lucide/svelte/icons/sticky-note";
import Trash from "@lucide/svelte/icons/trash-2";
import X from "@lucide/svelte/icons/x";
import { tick } from "svelte";
import type { Note } from "#lib/api/types.ts";
import { dueLabel, localDay } from "#lib/domain/dates.ts";
import { projectHref } from "#lib/domain/projects.ts";
import { lookColor, lookIcon } from "#lib/features/icons/icons.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { notes } from "#lib/stores/notes.svelte.ts";
import { projects } from "#lib/stores/projects.svelte.ts";
import { cn } from "#lib/ui/cn.ts";
import ContextMenu from "#lib/ui/ContextMenu.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import Menu from "#lib/ui/Menu.svelte";
import MenuCheckItem from "#lib/ui/MenuCheckItem.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import MenuSeparator from "#lib/ui/MenuSeparator.svelte";
import MenuSub from "#lib/ui/MenuSub.svelte";
import Textarea from "#lib/ui/Textarea.svelte";
import { toasts } from "#lib/ui/toast.svelte.ts";

let { note, hideProject = false }: { note: Note; hideProject?: boolean } =
  $props();

let project = $derived(
  note.projectId ? projects.byId.get(note.projectId) : undefined,
);
let written = $derived(
  dueLabel(localDay(new Date(note.createdAt)), clock.today),
);
let menuOpen = $state(false);
let editing = $state(false);
let draft = $state("");
let field = $state<HTMLTextAreaElement>();

async function edit() {
  draft = note.text;
  editing = true;
  await tick();
  field?.focus();
}

function finish() {
  if (!editing) return;
  editing = false;
  const text = draft.trim();
  if (text && text !== note.text) void notes.update(note.id, { text });
}

async function makeTask() {
  const task = await notes.toTask(note.id);
  if (task) toasts.show(`Task added: ${task.title}`);
}
</script>

{#snippet items()}
  <MenuItem icon={SquareCheck} label="Make a task" onSelect={makeTask} />
  <MenuSub icon={FolderKanban} label="Project" hint={project?.title} class="max-h-80 overflow-y-auto">
    {#each projects.active as p (p.id)}
      <MenuCheckItem label={p.title} checked={note.projectId === p.id} onSelect={() => notes.update(note.id, { projectId: p.id })} />
    {:else}
      <p class="px-2 py-1.5 text-sm text-fg-subtle">No active projects</p>
    {/each}
    {#if note.projectId}
      <MenuSeparator />
      <MenuItem icon={X} label="Remove from project" onSelect={() => notes.update(note.id, { projectId: null })} />
    {/if}
  </MenuSub>
  <MenuItem icon={Pencil} label="Edit" onSelect={edit} />
  <MenuSeparator />
  <MenuItem icon={Trash} label="Delete" danger onSelect={() => notes.remove(note.id)} />
{/snippet}

<ContextMenu menu={items}>
  <div role="listitem" class="group flex items-start gap-3 rounded-md px-2 py-1.5 hover:bg-hover has-focus-visible:bg-hover">
    <StickyNote class="mt-1 size-4 shrink-0 text-fg-subtle" strokeWidth={1.75} aria-hidden="true" />
    <div class="min-w-0 flex-1">
      {#if editing}
        <Textarea
          bind:value={draft}
          bind:ref={field}
          aria-label="Note"
          maxHeight={320}
          class="bg-transparent leading-6"
          onblur={finish}
          onkeydown={(e) => {
            if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
              e.preventDefault();
              e.currentTarget.blur();
            } else if (e.key === "Escape") {
              editing = false;
            }
          }}
        />
      {:else}
        <button type="button" class="block w-full text-left leading-6 whitespace-pre-wrap [overflow-wrap:anywhere] outline-none" onclick={edit}>{note.text}</button>
      {/if}
      <p class="flex min-w-0 items-center gap-2 text-sm text-fg-subtle">
        {#if project && !hideProject}
          {@const Icon = lookIcon(project.icon)}
          <a href={projectHref(project.id)} class="inline-flex min-w-0 items-center gap-1 hover:text-fg">
            <Icon class="size-3.5 shrink-0" color={lookColor(project)} strokeWidth={1.75} /><span class="truncate">{project.title}</span>
          </a>
        {/if}
        <span class="shrink-0 tabular-nums">{written}</span>
      </p>
    </div>
    <Menu bind:open={menuOpen}>
      {#snippet trigger({ props })}
        <IconButton
          {...props}
          icon={Ellipsis}
          label="Note actions"
          size="sm"
          class={cn(!menuOpen && "opacity-0 group-hover:opacity-100 group-focus-within:opacity-100 touch:opacity-100")}
        />
      {/snippet}
      {@render items()}
    </Menu>
  </div>
</ContextMenu>
