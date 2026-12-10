<script lang="ts">
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import Hash from "@lucide/svelte/icons/hash";
import { areaHref, type TagNode, tagTree } from "#lib/domain/tags.ts";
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
// Every area with its depth, parents before their children.
let areas = $derived.by(() => {
  const out: { node: TagNode; depth: number }[] = [];
  const walk = (nodes: TagNode[], depth: number) => {
    for (const node of nodes) {
      out.push({ node, depth });
      walk(node.children, depth + 1);
    }
  };
  walk(tagTree(tasks.allTags), 0);
  return out;
});

// TEMP: viewport diagnostics for the iOS tab bar gap.
let diag = $state("");
$effect(() => {
  const probe = (css: string) => {
    const el = document.createElement("div");
    el.style.cssText = `position:absolute;visibility:hidden;${css}`;
    document.body.append(el);
    const h = el.getBoundingClientRect().height;
    el.remove();
    return Math.round(h * 10) / 10;
  };
  const measure = () => {
    const shell = document.querySelector("body .fixed.inset-0");
    const nav = document.querySelector('nav[aria-label="Main"]');
    const vv = window.visualViewport;
    const r = (el: Element | null) => {
      const b = el?.getBoundingClientRect();
      return b ? `${Math.round(b.top)}-${Math.round(b.bottom)}` : "none";
    };
    diag = [
      `ua ${navigator.userAgent.match(/OS [\d_]+/)?.[0] ?? "?"}`,
      `standalone ${matchMedia("(display-mode: standalone)").matches}`,
      `screen ${screen.width}x${screen.height} dpr ${devicePixelRatio}`,
      `inner ${innerWidth}x${innerHeight}`,
      `client ${document.documentElement.clientHeight}`,
      `vv ${vv?.height} off ${vv?.offsetTop}`,
      `vh ${probe("height:100vh")} lvh ${probe("height:100lvh")} dvh ${probe("height:100dvh")} svh ${probe("height:100svh")}`,
      `safe top ${probe("height:env(safe-area-inset-top)")} bottom ${probe("height:env(safe-area-inset-bottom)")}`,
      `shell ${r(shell)} nav ${r(nav)}`,
    ].join("\n");
  };
  measure();
  addEventListener("resize", measure);
  return () => removeEventListener("resize", measure);
});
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
        {#each areas as { node, depth } (node.tag)}
          <ListRow href={areaHref(node.tag)} trailing={chevron}>
            {#snippet leading()}<Hash class="size-icon text-fg-subtle" strokeWidth={1.75} style="margin-left: {depth * 20}px" />{/snippet}
            {node.label}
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
  <pre class="px-4 py-2 text-xs whitespace-pre-wrap text-fg-muted">{diag}</pre>
</Page>
