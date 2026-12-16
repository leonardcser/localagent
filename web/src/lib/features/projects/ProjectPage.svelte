<script lang="ts">
import Ellipsis from "@lucide/svelte/icons/ellipsis";
import { onMount } from "svelte";
import type { Project } from "#lib/api/types.ts";
import { roughDuration } from "#lib/domain/dates.ts";
import { statusLabels } from "#lib/domain/projects.ts";
import NoteComposer from "#lib/features/notes/NoteComposer.svelte";
import NoteList from "#lib/features/notes/NoteList.svelte";
import TaskList from "#lib/features/tasks/TaskList.svelte";
import { notes } from "#lib/stores/notes.svelte.ts";
import { sessions } from "#lib/stores/sessions.svelte.ts";
import { tags } from "#lib/stores/tags.svelte.ts";
import IconButton from "#lib/ui/IconButton.svelte";
import ListSection from "#lib/ui/ListSection.svelte";
import Menu from "#lib/ui/Menu.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import Tag from "#lib/ui/Tag.svelte";
import { projectActions } from "./actions.ts";

let { project }: { project: Project } = $props();

let list = $derived(notes.byProject.get(project.id) ?? []);
let spent = $derived(sessions.projectSpent(project.id));
let running = $derived(sessions.isRunning({ projectId: project.id }));
let details = $derived(
  running || project.status !== "active" || !!project.tagId || spent >= 60_000,
);

onMount(() => void notes.load());
</script>

{#snippet intro()}
  <div class="flex flex-col gap-1.5 px-gutter pb-1">
    {#if project.description}
      <p class="whitespace-pre-wrap text-fg-muted [overflow-wrap:anywhere]">{project.description}</p>
    {/if}
    {#if details}
    <p class="flex flex-wrap items-center gap-x-3 gap-y-1 text-sm text-fg-subtle tabular-nums">
      {#if running}<span class="font-medium text-focus">Working</span>{/if}
      {#if project.status !== "active"}<span>{statusLabels[project.status]}</span>{/if}
      {#if project.tagId}<Tag tag={tags.path(project.tagId)} />{/if}
      {#if spent >= 60_000}<span>{roughDuration(spent)} spent</span>{/if}
    </p>
    {/if}
  </div>
{/snippet}

{#snippet menu()}
  <Menu>
    {#snippet trigger({ props })}
      <IconButton {...props} icon={Ellipsis} label="Project actions" />
    {/snippet}
    {#each projectActions(project) as a (a.label)}
      <MenuItem icon={a.icon} label={a.label} danger={a.danger} onSelect={a.run} />
    {/each}
  </Menu>
{/snippet}

<TaskList title={project.title} scope={{ project: project.id }} intro={project.description || details ? intro : undefined} {menu}>
  <ListSection title="Notes" count={list.length || undefined} class="mt-6">
    <NoteComposer projectId={project.id} placeholder="Write down a thought on {project.title}" />
    {#if list.length}<NoteList {list} label="Notes on {project.title}" hideProject />{/if}
  </ListSection>
</TaskList>
