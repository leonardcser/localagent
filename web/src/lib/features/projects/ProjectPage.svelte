<script lang="ts">
import Ellipsis from "@lucide/svelte/icons/ellipsis";
import { onMount } from "svelte";
import type { Project } from "#lib/api/types.ts";
import { roughDuration } from "#lib/domain/dates.ts";
import { statusLabels } from "#lib/domain/projects.ts";
import { areaHref } from "#lib/domain/tags.ts";
import Prose from "#lib/features/agent/Prose.svelte";
import NoteComposer from "#lib/features/notes/NoteComposer.svelte";
import NoteList from "#lib/features/notes/NoteList.svelte";
import TaskList from "#lib/features/tasks/TaskList.svelte";
import { links } from "#lib/stores/links.svelte.ts";
import { notes } from "#lib/stores/notes.svelte.ts";
import { sessions } from "#lib/stores/sessions.svelte.ts";
import { tags } from "#lib/stores/tags.svelte.ts";
import IconButton from "#lib/ui/IconButton.svelte";
import ListSection from "#lib/ui/ListSection.svelte";
import Menu from "#lib/ui/Menu.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import Tag from "#lib/ui/Tag.svelte";
import { projectActions } from "./actions.ts";
import ProjectLinks from "./ProjectLinks.svelte";
import ProjectMark from "./ProjectMark.svelte";

let { project }: { project: Project } = $props();

let list = $derived(notes.byProject.get(project.id) ?? []);
let spent = $derived(sessions.projectSpent(project.id));
let running = $derived(sessions.isRunning({ projectId: project.id }));
/** In the order they were added: the first is usually the main one. */
let linked = $derived(
  links.list
    .filter((l) => l.projectId === project.id)
    .toSorted((a, b) => a.createdAt - b.createdAt),
);
let area = $derived(project.tagId ? tags.path(project.tagId) : "");
let facts = $derived(
  running || project.status !== "active" || !!area || spent >= 60_000,
);

onMount(() => {
  void notes.load();
  void links.load();
});
</script>

{#snippet intro()}
  <div class="flex flex-col gap-3 px-gutter pb-1">
    {#if facts}
      <p class="flex flex-wrap items-center gap-x-3 gap-y-1 text-sm text-fg-subtle tabular-nums">
        {#if running}<span class="font-medium text-focus">Working</span>{/if}
        {#if project.status !== "active"}<span>{statusLabels[project.status]}</span>{/if}
        {#if area}<Tag tag={area} href={areaHref(area)} />{/if}
        {#if spent >= 60_000}<span>{roughDuration(spent)} spent</span>{/if}
      </p>
    {/if}
    {#if project.description}<Prose source={project.description} class="text-fg-muted" />{/if}
    {#if linked.length}<ProjectLinks {project} list={linked} />{/if}
  </div>
{/snippet}

{#snippet leading()}<ProjectMark {project} class="size-5" />{/snippet}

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

<TaskList title={project.title} scope={{ project: project.id }} {leading} intro={facts || project.description || linked.length ? intro : undefined} {menu}>
  <ListSection title="Notes" count={list.length || undefined} class="mt-6">
    <NoteComposer projectId={project.id} />
    {#if list.length}<NoteList {list} label="Notes on {project.title}" hideProject />{/if}
  </ListSection>
</TaskList>
