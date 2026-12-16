<script lang="ts">
import Hash from "@lucide/svelte/icons/hash";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import { areaHref, SEPARATOR } from "#lib/domain/tags.ts";
import TaskList from "#lib/features/tasks/TaskList.svelte";
import { tags } from "#lib/stores/tags.svelte.ts";
import EmptyState from "#lib/ui/EmptyState.svelte";
import Page from "#lib/ui/Page.svelte";

let path = $derived(
  (page.params.path ?? "").split("/").filter(Boolean).join(SEPARATOR),
);
let tag = $derived(tags.find(path));
let within = $derived(tag ? tags.subtree(tag.id) : new Set<string>());

// A renamed or moved tag keeps its page: the address follows the new path.
let shown: { path: string; id: string } | undefined;
$effect(() => {
  if (tag) shown = { path, id: tag.id };
  else if (shown?.path === path && tags.byId.has(shown.id))
    void goto(areaHref(tags.path(shown.id)), { replace: true });
});
</script>

<svelte:head><title>{tag?.name ?? path} · localagent</title></svelte:head>
{#if tag}
  <TaskList title={tags.path(tag.id).split(SEPARATOR).join(" / ")} scope={{ area: tag.id, within }} />
{:else if tags.loaded}
  <Page title={path.split(SEPARATOR).join(" / ")} empty>
    <EmptyState icon={Hash} title="No such tag" description="It may have been renamed or deleted." />
  </Page>
{/if}
