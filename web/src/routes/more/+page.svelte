<script lang="ts">
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import Hash from "@lucide/svelte/icons/hash";
import { areaHref } from "#lib/domain/tags.ts";
import {
  libraryItems,
  settingsItem,
  taskLists,
} from "#lib/features/shell/nav.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import List from "#lib/ui/List.svelte";
import ListRow from "#lib/ui/ListRow.svelte";
import ListSection from "#lib/ui/ListSection.svelte";
import Page from "#lib/ui/Page.svelte";

const lists = [...taskLists.slice(2), ...libraryItems];
let areas = $derived(tasks.allTags.filter((t) => !t.includes("::")));
</script>

<svelte:head><title>More · localagent</title></svelte:head>

{#snippet chevron()}<ChevronRight class="size-4 text-fg-subtle" strokeWidth={1.75} />{/snippet}

<Page title="More">
  <ListSection title="Lists">
    <List>
      {#each lists as item (item.id)}
        <ListRow href={item.href} trailing={chevron}>
          {#snippet leading()}<item.icon class="size-icon text-accent" strokeWidth={1.75} />{/snippet}
          {item.label}
        </ListRow>
      {/each}
    </List>
  </ListSection>
  {#if areas.length > 0}
    <ListSection title="Areas">
      <List>
        {#each areas as tag (tag)}
          <ListRow href={areaHref(tag)} trailing={chevron}>
            {#snippet leading()}<Hash class="size-icon text-fg-subtle" strokeWidth={1.75} />{/snippet}
            {tag}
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
