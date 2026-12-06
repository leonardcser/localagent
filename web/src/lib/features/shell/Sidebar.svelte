<script lang="ts">
import { untrack } from "svelte";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import Hash from "@lucide/svelte/icons/hash";
import Search from "@lucide/svelte/icons/search";
import { page } from "$app/state";
import { areaHref, type TagNode, tagTree } from "#lib/domain/tags.ts";
import { chat } from "#lib/stores/chat.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Kbd from "#lib/ui/Kbd.svelte";
import SidebarItem from "#lib/ui/SidebarItem.svelte";
import {
  agentItem,
  isActive,
  libraryItems,
  settingsItem,
  taskLists,
} from "./nav.ts";
import { palette } from "./palette.svelte.ts";

let tree = $derived(tagTree(tasks.allTags));
// Parents start collapsed. Opening an area expands its parents once; the
// disclosure buttons stay in charge after that.
let expanded = $state(new Set<string>());
let collapsed = $derived({ has: (tag: string) => !expanded.has(tag) });
$effect(() => {
  const m = pathname.match(/^\/area\/(.+)$/);
  if (!m) return;
  const parts = m[1].split("/");
  const parents = parts
    .slice(1)
    .map((_, i) => parts.slice(0, i + 1).join("::"));
  const open = untrack(() => expanded);
  if (parents.some((tag) => !open.has(tag)))
    expanded = new Set([...open, ...parents]);
});

function count(id: string): number | undefined {
  const c = tasks.counts;
  return id === "today" ? c.today : id === "inbox" ? c.inbox : undefined;
}

function toggle(tag: string) {
  const next = new Set(expanded);
  if (next.has(tag)) next.delete(tag);
  else next.add(tag);
  expanded = next;
}

let pathname = $derived(decodeURIComponent(page.url.pathname));
</script>

{#snippet areas(nodes: TagNode[], depth: number)}
  {#each nodes as node (node.tag)}
    {@const href = areaHref(node.tag)}
    <div class="relative">
      <SidebarItem
        {href}
        label={node.label}
        count={tasks.counts.areas[node.tag]}
        active={pathname === decodeURIComponent(href)}
        icon={Hash}
        disclosure={node.children.length > 0}
        {depth}
      />
      {#if node.children.length > 0}
        <button
          type="button"
          aria-label={collapsed.has(node.tag) ? `Expand ${node.label}` : `Collapse ${node.label}`}
          aria-expanded={!collapsed.has(node.tag)}
          class="absolute top-0 right-1 flex h-ctl-sm w-6 items-center justify-center rounded-sm text-fg-subtle hover:bg-hover hover:text-fg touch:h-ctl-md touch:w-7"
          onclick={() => toggle(node.tag)}
        >
          <ChevronRight
            class="size-3.5 transition-transform duration-150 {collapsed.has(node.tag) ? '' : 'rotate-90'}"
            strokeWidth={2}
          />
        </button>
      {/if}
    </div>
    {#if node.children.length > 0 && !collapsed.has(node.tag)}
      {@render areas(node.children, depth + 1)}
    {/if}
  {/each}
{/snippet}

<nav
  aria-label="Main"
  class="flex h-full w-sidebar shrink-0 flex-col border-r border-border bg-sidebar pt-safe"
>
  <div class="px-3 pt-3 pb-2">
    <button
      type="button"
      class="flex h-ctl-md w-full items-center gap-2 rounded-md bg-fill px-2.5 text-base text-fg-subtle shadow-[inset_0_0_0_1px_var(--color-border)] transition-colors hover:text-fg-muted"
      onclick={() => palette.show()}
    >
      <Search class="size-icon" strokeWidth={1.75} />
      <span class="flex-1 text-left">Search</span>
      <Kbd keys="mod+k" />
    </button>
  </div>

  <div class="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-3 pb-3">
    <div class="flex flex-col gap-px">
      <SidebarItem
        href={agentItem.href}
        label={agentItem.label}
        icon={agentItem.icon}
        active={isActive("/", pathname)}
        dot={chat.unread > 0}
      />
    </div>

    <div class="flex flex-col gap-px">
      {#each taskLists as item (item.id)}
        <SidebarItem
          href={item.href}
          label={item.label}
          icon={item.icon}
          count={count(item.id)}
          active={isActive(item.href, pathname)}
        />
      {/each}
    </div>

    <div class="flex flex-col gap-px">
      {#each libraryItems as item (item.id)}
        <SidebarItem
          href={item.href}
          label={item.label}
          icon={item.icon}
          active={isActive(item.href, pathname)}
        />
      {/each}
    </div>

    {#if tree.length > 0}
      <div class="flex flex-col gap-px">
        <h2 class="px-2 pb-1 text-sm font-medium text-fg-subtle">Areas</h2>
        {@render areas(tree, 0)}
      </div>
    {/if}
  </div>

  <div class="border-t border-border px-3 py-2 pb-[max(0.5rem,env(safe-area-inset-bottom))]">
    <SidebarItem
      href={settingsItem.href}
      label={settingsItem.label}
      icon={settingsItem.icon}
      active={isActive(settingsItem.href, pathname)}
    />
  </div>
</nav>
