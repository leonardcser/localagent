<script lang="ts">
import { untrack } from "svelte";
import Check from "@lucide/svelte/icons/check";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import Hash from "@lucide/svelte/icons/hash";
import PanelLeft from "@lucide/svelte/icons/panel-left";
import Search from "@lucide/svelte/icons/search";
import { page } from "$app/state";
import { areaHref, SEPARATOR, type TagNode } from "#lib/domain/tags.ts";
import AreaMenu from "#lib/features/areas/AreaMenu.svelte";
import { areaHue, markColor } from "#lib/features/areas/areaColor.ts";
import { projectHref } from "#lib/domain/projects.ts";
import ProjectMark from "#lib/features/projects/ProjectMark.svelte";
import { chat } from "#lib/stores/chat.svelte.ts";
import { projects } from "#lib/stores/projects.svelte.ts";
import { tags } from "#lib/stores/tags.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import { cn } from "#lib/ui/cn.ts";
import IconButton from "#lib/ui/IconButton.svelte";
import Kbd from "#lib/ui/Kbd.svelte";
import SidebarItem from "#lib/ui/SidebarItem.svelte";
import Tooltip from "#lib/ui/Tooltip.svelte";
import HabitRing from "#lib/features/habits/HabitRing.svelte";
import SessionPill from "#lib/features/sessions/SessionPill.svelte";
import { dayStanding } from "#lib/features/today/day.svelte.ts";
import {
  agentItem,
  isActive,
  libraryItems,
  type NavItem,
  planItems,
  reviewItems,
  settingsItem,
  todayItem,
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

// Parents start collapsed. Opening an area expands its parents once; the
// disclosure buttons stay in charge after that.
let expanded = $state(new Set<string>());
let collapsed = $derived({ has: (id: string) => !expanded.has(id) });
$effect(() => {
  const m = pathname.match(/^\/area\/(.+)$/);
  if (!m) return;
  const parts = m[1].split("/");
  const parents = parts
    .slice(1)
    .map((_, i) => tags.find(parts.slice(0, i + 1).join(SEPARATOR))?.id)
    .filter((id) => id !== undefined);
  const open = untrack(() => expanded);
  if (parents.some((id) => !open.has(id)))
    expanded = new Set([...open, ...parents]);
});

function count(id: string): number | undefined {
  return id === "inbox" ? tasks.counts.inbox : undefined;
}

function toggle(id: string) {
  const next = new Set(expanded);
  if (next.has(id)) next.delete(id);
  else next.add(id);
  expanded = next;
}

let pathname = $derived(decodeURIComponent(page.url.pathname));

/** The tag being renamed in place. */
let renaming = $state<string | null>(null);

function focusSelect(el: HTMLInputElement) {
  el.focus();
  el.select();
}

/** Renames a tag; its page follows the new path. */
function rename(node: TagNode, name: string) {
  // Enter ends the edit, then the field's blur would submit it again.
  if (renaming !== node.tag.id) return;
  renaming = null;
  name = name.trim();
  if (name && name !== node.tag.name) void tags.update(node.tag.id, { name });
}
</script>

{#snippet areas(nodes: TagNode[], depth: number)}
  {#each nodes as node (node.tag.id)}
    {@const id = node.tag.id}
    {@const href = areaHref(tags.path(id))}
    {@const area = tags.area(id)}
    {@const color = area ? markColor(areaHue(area)) : undefined}
    <!-- Double-click renames in place; the context menu offers it too. The
         first click follows the link, so that navigation must not reset
         focus, which would blur and close the name field. -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="relative" data-sveltekit-reset="false" ondblclick={(e) => {
        // The disclosure button toggles; double-clicking it is not a rename.
        if (!compact && !(e.target as Element).closest("button")) renaming = id;
      }}>
      {#if renaming === id}
        <div class="flex h-ctl-sm items-center gap-2 rounded-md bg-selected pr-1 touch:h-ctl-md" style:padding-left="{8 + depth * 16}px">
          <Hash class="size-icon shrink-0" style="color: {color}" strokeWidth={1.75} />
          <input
            {@attach focusSelect}
            aria-label="Area name"
            value={node.tag.name}
            class="min-w-0 flex-1 bg-transparent text-base text-fg outline-none"
            onkeydown={(e) => {
              if (e.key === "Enter") rename(node, e.currentTarget.value);
              else if (e.key === "Escape") renaming = null;
            }}
            onblur={(e) => rename(node, e.currentTarget.value)}
          />
        </div>
      {:else}
        <AreaMenu tag={node.tag} onrename={compact ? undefined : () => (renaming = id)}>
          <SidebarItem
            {href}
            label={node.tag.name}
            count={tasks.counts.byTag[id]}
            active={pathname === decodeURIComponent(href)}
            icon={Hash}
            iconColor={color}
            disclosure={!compact && node.children.length > 0}
            {depth}
            {compact}
          />
        </AreaMenu>
      {/if}
      {#if !compact && node.children.length > 0 && renaming !== id}
        <button
          type="button"
          aria-label={collapsed.has(id) ? `Expand ${node.tag.name}` : `Collapse ${node.tag.name}`}
          aria-expanded={!collapsed.has(id)}
          class="absolute top-0 right-1 flex h-ctl-sm w-6 items-center justify-center rounded-sm text-fg-subtle hover:bg-hover hover:text-fg touch:h-ctl-md touch:w-7"
          onclick={() => toggle(id)}
        >
          <ChevronRight
            class="size-3.5 transition-transform duration-150 {collapsed.has(id) ? '' : 'rotate-90'}"
            strokeWidth={2}
          />
        </button>
      {/if}
    </div>
    {#if !compact && node.children.length > 0 && !collapsed.has(id)}
      {@render areas(node.children, depth + 1)}
    {/if}
  {/each}
{/snippet}

{#snippet group(title: string, items: NavItem[])}
  <div class="flex flex-col gap-px">
    {#if compact}
      <h2 class="sr-only">{title}</h2>
    {:else}
      <h2 class="px-2 pb-1 text-sm font-medium text-fg-subtle">{title}</h2>
    {/if}
    {#each items as item (item.id)}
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
    <SessionPill {compact} />

    <div class="flex flex-col gap-px">
      <SidebarItem
        href={todayItem.href}
        label={todayItem.label}
        icon={todayItem.icon}
        active={isActive(todayItem.href, pathname)}
        {compact}
      >
        {#snippet trailing()}
          {@const s = dayStanding.status}
          <!-- A pie, not a ring: a partial ring reads as loading. -->
          {#if s.won}
            <HabitRing value={1} class="size-3.5"><Check class="size-2.5" strokeWidth={3} /><span class="sr-only">Day won</span></HabitRing>
          {:else if s.share > 0}
            <span role="img" aria-label="{Math.round(s.share * 100)}% of the day won" class="size-3 rounded-full shadow-[inset_0_0_0_1px_var(--color-habit-fill)]"
              style:background="conic-gradient(var(--color-habit-fill) {s.share * 360}deg, transparent 0)"></span>
          {/if}
        {/snippet}
      </SidebarItem>
      <SidebarItem
        href={agentItem.href}
        label={agentItem.label}
        icon={agentItem.icon}
        active={isActive(agentItem.href, pathname)}
        dot={chat.unread > 0}
        {compact}
      />
    </div>

    {@render group("Plan", planItems)}
    {@render group("Review", reviewItems)}

    {@render group("Library", libraryItems)}

    {#if projects.active.length > 0}
      <div class="flex flex-col gap-px">
        {#if compact}
          <h2 class="sr-only">Projects</h2>
        {:else}
          <h2 class="px-2 pb-1 text-sm font-medium text-fg-subtle">Projects</h2>
        {/if}
        {#each projects.active as p (p.id)}
          {#snippet mark()}<ProjectMark project={p} />{/snippet}
          <SidebarItem
            href={projectHref(p.id)}
            label={p.title}
            count={tasks.counts.byProject[p.id]}
            active={pathname === projectHref(p.id)}
            {mark}
            {compact}
          />
        {/each}
      </div>
    {/if}

    {#if tags.tree.length > 0}
      <div class="flex flex-col gap-px">
        {#if compact}
          <h2 class="sr-only">Areas</h2>
        {:else}
          <h2 class="px-2 pb-1 text-sm font-medium text-fg-subtle">Areas</h2>
        {/if}
        {@render areas(tags.tree, 0)}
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
