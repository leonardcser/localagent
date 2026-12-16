<script lang="ts">
import FolderKanban from "@lucide/svelte/icons/folder-kanban";
import Plus from "@lucide/svelte/icons/plus";
import { onMount } from "svelte";
import { projectStatuses, statusLabels } from "#lib/domain/projects.ts";
import { provideNewItem } from "#lib/features/shell/shortcuts.svelte.ts";
import { notes } from "#lib/stores/notes.svelte.ts";
import { projects } from "#lib/stores/projects.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import EmptyState from "#lib/ui/EmptyState.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import List from "#lib/ui/List.svelte";
import ListSection from "#lib/ui/ListSection.svelte";
import Page from "#lib/ui/Page.svelte";
import ProjectRow from "./ProjectRow.svelte";
import { projectUi } from "./projectUi.svelte.ts";

let groups = $derived(
  projectStatuses
    .map((status) => ({
      status,
      list: projects.list.filter((p) => p.status === status),
    }))
    .filter((g) => g.list.length),
);

onMount(() => {
  void notes.load();
  return provideNewItem("New project", () => projectUi.add());
});
</script>

<Page title="Projects" empty={projects.loaded && !projects.list.length}>
  {#snippet actions()}
    <IconButton icon={Plus} label="New project" shortcut="n" onclick={() => projectUi.add()} />
  {/snippet}

  {#if !projects.loaded}
    <p class="px-gutter text-fg-muted" role="status">Loading projects…</p>
  {:else if !projects.list.length}
    <EmptyState icon={FolderKanban} title="Start a project" description="Ongoing work without a deadline, like an app or a garden. Keep its tasks, notes and time together.">
      <Button variant="primary" icon={Plus} onclick={() => projectUi.add()}>Add a project</Button>
    </EmptyState>
  {:else}
    {#each groups as g (g.status)}
      <ListSection title={statusLabels[g.status]} count={g.list.length}>
        <List label="{statusLabels[g.status]} projects">
          {#each g.list as p (p.id)}<div role="listitem"><ProjectRow project={p} /></div>{/each}
        </List>
      </ListSection>
    {/each}
  {/if}
</Page>
