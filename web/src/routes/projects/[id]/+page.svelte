<script lang="ts">
import FolderKanban from "@lucide/svelte/icons/folder-kanban";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import ProjectPage from "#lib/features/projects/ProjectPage.svelte";
import { projects } from "#lib/stores/projects.svelte.ts";
import EmptyState from "#lib/ui/EmptyState.svelte";
import Page from "#lib/ui/Page.svelte";

let project = $derived(projects.byId.get(page.params.id ?? ""));

// A project deleted from its own page leaves for the list.
let shown: string | undefined;
$effect(() => {
  if (project) shown = project.id;
  else if (shown === page.params.id) void goto("/projects", { replace: true });
});
</script>

<svelte:head><title>{project?.title ?? "Project"} · localagent</title></svelte:head>
{#if project}
  <ProjectPage {project} />
{:else if projects.loaded}
  <Page title="Project" empty>
    <EmptyState icon={FolderKanban} title="No such project" description="It may have been deleted." />
  </Page>
{/if}
