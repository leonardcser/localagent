<script lang="ts">
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import Hash from "@lucide/svelte/icons/hash";
import { projectHref } from "#lib/domain/projects.ts";
import { areaHref, type TagNode } from "#lib/domain/tags.ts";
import ProjectMark from "#lib/features/projects/ProjectMark.svelte";
import {
  libraryItems,
  planItems,
  reviewItems,
  settingsItem,
  tabItems,
} from "#lib/features/shell/nav.ts";
import { projects } from "#lib/stores/projects.svelte.ts";
import { tags } from "#lib/stores/tags.svelte.ts";
import List from "#lib/ui/List.svelte";
import ListRow from "#lib/ui/ListRow.svelte";
import ListSection from "#lib/ui/ListSection.svelte";
import Page from "#lib/ui/Page.svelte";

// Everything the tab bar has no room for.
const inTabs = new Set(tabItems.map((i) => i.id));
const sections = [
  { title: "Plan", items: planItems.filter((i) => !inTabs.has(i.id)) },
  { title: "Review", items: reviewItems },
  { title: "Library", items: libraryItems },
];
// Every area with its depth, parents before their children.
let areas = $derived.by(() => {
  const out: { node: TagNode; depth: number }[] = [];
  const walk = (nodes: TagNode[], depth: number) => {
    for (const node of nodes) {
      out.push({ node, depth });
      walk(node.children, depth + 1);
    }
  };
  walk(tags.tree, 0);
  return out;
});
</script>

<svelte:head><title>More · localagent</title></svelte:head>

{#snippet chevron()}<ChevronRight class="size-4 text-fg-subtle" strokeWidth={1.75} />{/snippet}

<Page title="More">
  {#each sections as section (section.title)}
    <ListSection title={section.title}>
      <List>
        {#each section.items as item (item.id)}
          <ListRow href={item.href} trailing={chevron}>
            {#snippet leading()}<item.icon class="size-icon text-accent" strokeWidth={1.75} />{/snippet}
            {item.label}
          </ListRow>
        {/each}
      </List>
    </ListSection>
  {/each}
  {#if projects.active.length > 0}
    <ListSection title="Projects">
      <List>
        {#each projects.active as p (p.id)}
          <ListRow href={projectHref(p.id)} trailing={chevron}>
            {#snippet leading()}<ProjectMark project={p} />{/snippet}
            {p.title}
          </ListRow>
        {/each}
      </List>
    </ListSection>
  {/if}
  {#if areas.length > 0}
    <ListSection title="Areas">
      <List>
        {#each areas as { node, depth } (node.tag.id)}
          <ListRow href={areaHref(tags.path(node.tag.id))} trailing={chevron}>
            {#snippet leading()}<Hash class="size-icon text-fg-subtle" strokeWidth={1.75} style="margin-left: {depth * 20}px" />{/snippet}
            {node.tag.name}
          </ListRow>
        {/each}
      </List>
    </ListSection>
  {/if}
  <ListSection title="App">
    <List>
      <ListRow href={settingsItem.href} trailing={chevron}>
        {#snippet leading()}<settingsItem.icon class="size-icon text-fg-subtle" strokeWidth={1.75} />{/snippet}
        {settingsItem.label}
      </ListRow>
    </List>
  </ListSection>
</Page>
