<script lang="ts">
import { untrack } from "svelte";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import Hash from "@lucide/svelte/icons/hash";
import PanelLeft from "@lucide/svelte/icons/panel-left";
import Search from "@lucide/svelte/icons/search";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import {
  areaHref,
  inArea,
  type TagNode,
  tagPath,
  tagTree,
} from "#lib/domain/tags.ts";
import { chat } from "#lib/stores/chat.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import AreaMenu from "#lib/features/areas/AreaMenu.svelte";
import { areaHue, markColor } from "#lib/features/areas/areaColor.ts";
import { areas as areaColors } from "#lib/stores/areas.svelte.ts";
import { cn } from "#lib/ui/cn.ts";
import IconButton from "#lib/ui/IconButton.svelte";
import Kbd from "#lib/ui/Kbd.svelte";
import SidebarItem from "#lib/ui/SidebarItem.svelte";
import Tooltip from "#lib/ui/Tooltip.svelte";
import {
  agentItem,
  isActive,
  libraryItems,
  settingsItem,
  taskLists,
} from "./nav.ts";
import { palette } from "./palette.svelte.ts";
import { sidebar } from "./sidebar.svelte.ts";

let compact = $derived(sidebar.collapsed);
let resizing = $state(false);

/** Drags the right edge: a width between the limits, or the icon rail. */
function resize(e: PointerEvent) {
  if (e.button !== 0) return;
  e.preventDefault();
  const handle = e.currentTarget as HTMLElement;
  handle.setPointerCapture(e.pointerId);
  const x0 = e.clientX;
  const w0 = sidebar.shown;
  resizing = true;
  const move = (ev: PointerEvent) => sidebar.resizeTo(w0 + ev.clientX - x0);
  const end = () => {
    resizing = false;
    handle.removeEventListener("pointermove", move);
    handle.removeEventListener("pointerup", end);
    handle.removeEventListener("pointercancel", end);
  };
  handle.addEventListener("pointermove", move);
  handle.addEventListener("pointerup", end);
  handle.addEventListener("pointercancel", end);
}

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

/** The area being renamed in place. */
let renaming = $state<string | null>(null);

function focusSelect(el: HTMLInputElement) {
  el.focus();
  el.select();
}

/** Renames the area's last level; its page and open parents follow it. */
async function rename(node: TagNode, label: string) {
  // Enter ends the edit, then the field's blur would submit it again.
  if (renaming !== node.tag) return;
  renaming = null;
  label = label.trim();
  if (!label || label === node.label) return;
  const to = [...tagPath(node.tag).slice(0, -1), label].join("::");
  if (!(await areaColors.rename(node.tag, to))) return;
  const moved = (tag: string) =>
    inArea(tag, node.tag) ? to + tag.slice(node.tag.length) : tag;
  expanded = new Set([...expanded].map(moved));
  const open = pathname
    .match(/^\/area\/(.+)$/)?.[1]
    .split("/")
    .join("::");
  if (open && moved(open) !== open)
    void goto(areaHref(moved(open)), { replaceState: true });
}
</script>

{#snippet areas(nodes: TagNode[], depth: number)}
  {#each nodes as node (node.tag)}
    {@const href = areaHref(node.tag)}
    {@const color = markColor(areaHue(tagPath(node.tag)[0]))}
    <!-- Double-click renames in place; the context menu offers it too. The
         first click follows the link, so that navigation must not reset
         focus, which would blur and close the name field. -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="relative" data-sveltekit-reset="false" ondblclick={(e) => {
        // The disclosure button toggles; double-clicking it is not a rename.
        if (!compact && !(e.target as Element).closest("button")) renaming = node.tag;
      }}>
      {#if renaming === node.tag}
        <div class="flex h-ctl-sm items-center gap-2 rounded-md bg-selected pr-1 touch:h-ctl-md" style:padding-left="{8 + depth * 16}px">
          <Hash class="size-icon shrink-0" style="color: {color}" strokeWidth={1.75} />
          <input
            {@attach focusSelect}
            aria-label="Area name"
            value={node.label}
            class="min-w-0 flex-1 bg-transparent text-base text-fg outline-none"
            onkeydown={(e) => {
              if (e.key === "Enter") rename(node, e.currentTarget.value);
              else if (e.key === "Escape") renaming = null;
            }}
            onblur={(e) => rename(node, e.currentTarget.value)}
          />
        </div>
      {:else}
        <AreaMenu tag={node.tag} onrename={compact ? undefined : () => (renaming = node.tag)}>
          <SidebarItem
            {href}
            label={node.label}
            count={tasks.counts.areas[node.tag]}
            active={pathname === decodeURIComponent(href)}
            icon={Hash}
            iconColor={color}
            disclosure={!compact && node.children.length > 0}
            {depth}
            {compact}
          />
        </AreaMenu>
      {/if}
      {#if !compact && node.children.length > 0 && renaming !== node.tag}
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
    {#if !compact && node.children.length > 0 && !collapsed.has(node.tag)}
      {@render areas(node.children, depth + 1)}
    {/if}
  {/each}
{/snippet}

<nav
  aria-label="Main"
  class={cn(
    "relative flex h-full shrink-0 flex-col border-r border-border bg-sidebar pt-safe",
    !resizing && "transition-[width] duration-150 ease-out",
  )}
  style:width="{sidebar.shown}px"
>
  <div class={cn("pt-3 pb-2", compact ? "px-2" : "px-3")}>
    {#if compact}
      <Tooltip label="Search" shortcut="mod+k" side="right">
        {#snippet trigger({ props })}
          <button
            {...props}
            type="button"
            aria-label="Search"
            class="flex h-ctl-md w-full items-center justify-center rounded-md bg-fill text-fg-subtle shadow-[inset_0_0_0_1px_var(--color-border)] transition-colors hover:text-fg-muted"
            onclick={() => palette.show()}
          >
            <Search class="size-icon" strokeWidth={1.75} />
          </button>
        {/snippet}
      </Tooltip>
    {:else}
      <button
        type="button"
        class="flex h-ctl-md w-full items-center gap-2 rounded-md bg-fill px-2.5 text-base text-fg-subtle shadow-[inset_0_0_0_1px_var(--color-border)] transition-colors hover:text-fg-muted"
        onclick={() => palette.show()}
      >
        <Search class="size-icon" strokeWidth={1.75} />
        <span class="flex-1 text-left">Search</span>
        <Kbd keys="mod+k" />
      </button>
    {/if}
  </div>

  <div class={cn("flex min-h-0 flex-1 flex-col gap-4 overflow-x-hidden overflow-y-auto pb-3", compact ? "px-2" : "px-3")}>
    <div class="flex flex-col gap-px">
      <SidebarItem
        href={agentItem.href}
        label={agentItem.label}
        icon={agentItem.icon}
        active={isActive("/", pathname)}
        dot={chat.unread > 0}
        {compact}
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
          {compact}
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
          {compact}
        />
      {/each}
    </div>

    {#if tree.length > 0}
      <div class="flex flex-col gap-px">
        {#if compact}
          <h2 class="sr-only">Areas</h2>
        {:else}
          <h2 class="px-2 pb-1 text-sm font-medium text-fg-subtle">Areas</h2>
        {/if}
        {@render areas(tree, 0)}
      </div>
    {/if}
  </div>

  <div
    class={cn(
      "flex gap-1 border-t border-border py-2 pb-[max(0.5rem,env(safe-area-inset-bottom))]",
      compact ? "flex-col px-2" : "items-center px-3",
    )}
  >
    <div class="min-w-0 flex-1">
      <SidebarItem
        href={settingsItem.href}
        label={settingsItem.label}
        icon={settingsItem.icon}
        active={isActive(settingsItem.href, pathname)}
        {compact}
      />
    </div>
    <IconButton
      icon={PanelLeft}
      label={compact ? "Expand sidebar" : "Collapse sidebar"}
      shortcut={"mod+\\"}
      size="sm"
      class={compact ? "w-full" : ""}
      onclick={() => sidebar.toggle()}
    />
  </div>

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="group absolute inset-y-0 -right-1 z-10 w-2 cursor-col-resize touch-none"
    title="Drag to resize, double-click to collapse"
    onpointerdown={resize}
    ondblclick={() => sidebar.toggle()}
  >
    <div class={cn("mx-auto h-full w-0.5 transition-colors", resizing ? "bg-accent" : "group-hover:bg-border-strong")}></div>
  </div>
</nav>
