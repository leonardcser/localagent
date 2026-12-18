<script lang="ts">
import MentionedIn from "#lib/features/mentions/MentionedIn.svelte";
import MentionField from "#lib/features/mentions/MentionField.svelte";
import MentionText from "#lib/features/mentions/MentionText.svelte";
import ProjectMark from "#lib/features/projects/ProjectMark.svelte";
import FolderKanban from "@lucide/svelte/icons/folder-kanban";
import Pencil from "@lucide/svelte/icons/pencil";
import SquareCheck from "@lucide/svelte/icons/square-check";
import StickyNote from "@lucide/svelte/icons/sticky-note";
import Trash from "@lucide/svelte/icons/trash-2";
import { tick } from "svelte";
import type { Note } from "#lib/api/types.ts";
import { countedDay, dueLabel } from "#lib/domain/dates.ts";
import { plainText } from "#lib/domain/mentions.ts";
import { noteAnchor } from "#lib/domain/notes.ts";
import { projectHref } from "#lib/domain/projects.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { notes } from "#lib/stores/notes.svelte.ts";
import { projects } from "#lib/stores/projects.svelte.ts";
import { cn } from "#lib/ui/cn.ts";
import ActionItems from "#lib/ui/ActionItems.svelte";
import ActionsButton from "#lib/ui/ActionsButton.svelte";
import ContextMenu from "#lib/ui/ContextMenu.svelte";
import { mouse } from "#lib/ui/mouse.ts";
import { toasts } from "#lib/ui/toast.svelte.ts";
import type { RowAction } from "#lib/ui/types.ts";

let { note, hideProject = false }: { note: Note; hideProject?: boolean } =
  $props();

let project = $derived(
  note.projectId ? projects.byId.get(note.projectId) : undefined,
);
let written = $derived(
  dueLabel(countedDay(new Date(note.createdAt)), clock.today),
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

const move = (projectId: string | null) => () =>
  void notes.update(note.id, { projectId });
let actions = $derived<RowAction[]>([
  { label: "Make a task", icon: SquareCheck, run: makeTask },
  {
    label: "Project",
    icon: FolderKanban,
    hint: project?.title,
    choices: [
      {
        id: "",
        label: "No project",
        checked: !note.projectId,
        run: move(null),
      },
      ...projects.list
        .filter((p) => p.status === "active" || p.id === note.projectId)
        .map((p) => ({
          id: p.id,
          label: p.title,
          checked: p.id === note.projectId,
          run: move(p.id),
        })),
    ],
  },
  { label: "Edit", icon: Pencil, run: edit },
  {
    label: "Delete",
    icon: Trash,
    danger: true,
    run: () => notes.remove(note.id),
  },
]);
</script>

{#snippet menu()}<ActionItems {actions} />{/snippet}

<ContextMenu {menu} disabled={!mouse.current}>
  <div role="listitem" id={noteAnchor(note.id)} class="group flex items-start gap-3 rounded-md px-2 py-1.5 hover:bg-hover has-focus-visible:bg-hover">
    <StickyNote class="mt-1 size-4 shrink-0 text-fg-subtle" strokeWidth={1.75} aria-hidden="true" />
    <div class="min-w-0 flex-1">
      {#if editing}
        <MentionField
          bind:value={draft}
          self={{ kind: "note", id: note.id }}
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
        <MentionText text={note.text} onedit={edit} class="leading-6" />
      {/if}
      <p class="flex min-w-0 items-center gap-2 text-sm text-fg-subtle">
        {#if project && !hideProject}
          <a href={projectHref(project.id)} class="inline-flex min-w-0 items-center gap-1 hover:text-fg">
            <ProjectMark {project} class="size-3.5" /><span class="truncate">{project.title}</span>
          </a>
        {/if}
        <span class="shrink-0 tabular-nums">{written}</span>
      </p>
      <MentionedIn of={{ kind: "note", id: note.id }} class="mt-1" />
    </div>
    <ActionsButton
      name="Note"
      subtitle={plainText(note.text)}
      {actions}
      bind:open={menuOpen}
      size="sm"
      class={mouse.current ? cn(!menuOpen && "opacity-0 group-hover:opacity-100 group-focus-within:opacity-100") : "-mt-2.5 -mr-2"}
    />
  </div>
</ContextMenu>
