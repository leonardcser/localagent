<script lang="ts">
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
// Parents start collapsed; the path to the open area is always expanded.
let expanded = $state(new Set<string>());
let collapsed = $derived.by(() => {
  const open = new Set(expanded);
  const m = pathname.match(/^\/area\/(.+)$/);
  if (m) {
    const parts = m[1].split("/");
    for (let i = 1; i < parts.length; i++)
      open.add(parts.slice(0, i).join("::"));
  }
  return { has: (tag: string) => !open.has(tag) };
});

function count(id: string): number | undefined {
  const c = tasks.counts;
  return id === "today" ? c.today : id === "inbox" ? c.inbox : undefined;
}

function toggle(tag: string) {
  const next = new Set(expanded);
  if (next.has(tag)) next.delete(tag);
  else next.add(tag);
  collapsed = next;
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
        icon={node.children.length > 0 ? undefined : Hash}
        reserveIcon={node.children.length > 0}
        {depth}
      />
      {#if node.children.length > 0}
        <button
          type="button"
          aria-label={collapsed.has(node.tag) ? `Expand ${node.label}` : `Collapse ${node.label}`}
          aria-expanded={!collapsed.has(node.tag)}
          class="absolute top-0 flex h-ctl-sm w-6 items-center justify-center rounded-sm text-fg-subtle hover:text-fg touch:h-ctl-md touch:w-7"
          style:left="{depth * 16 + 4}px"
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
