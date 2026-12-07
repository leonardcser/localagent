<script lang="ts">
import Ellipsis from "@lucide/svelte/icons/ellipsis";
import { page } from "$app/state";
import { chat } from "#lib/stores/chat.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import { cn } from "#lib/ui/cn.ts";
import { agentItem, isActive, taskLists } from "./nav.ts";

const items = [
  agentItem,
  taskLists[0],
  taskLists[1],
  { id: "more", label: "More", href: "/more", icon: Ellipsis, key: "" },
];

// "More" stays highlighted on the pages it leads to.
function active(href: string, pathname: string): boolean {
  if (href !== "/more") return isActive(href, pathname);
  return !items.slice(0, 3).some((i) => isActive(i.href, pathname));
}
</script>

<nav
  aria-label="Main"
  class="flex shrink-0 border-t border-border bg-bg/85 pb-tabbar backdrop-blur-xl backdrop-saturate-150"
>
  {#each items as item (item.id)}
    {@const on = active(item.href, page.url.pathname)}
    <a
      href={item.href}
      aria-current={on ? "page" : undefined}
      class={cn(
        "relative flex h-12.5 flex-1 flex-col items-center justify-center gap-0.5 text-[0.625rem] leading-3 font-medium",
        on ? "text-accent" : "text-fg-subtle",
      )}
    >
      <span class="relative">
        <item.icon class="size-6" strokeWidth={on ? 2 : 1.75} />
        <!-- Badges sit beside the icon's top-right corner, never over its strokes. -->
        {#if item.id === "agent" && chat.unread > 0}
          <span class="absolute -top-0.5 -right-1.5 size-2 rounded-full bg-accent"></span>
        {:else if item.id === "today" && tasks.counts.today > 0}
          <span
            class="absolute -top-1 left-[calc(100%+1px)] h-4 min-w-4 rounded-full bg-fill-strong px-1 text-center text-[0.625rem] leading-4 font-semibold text-fg-muted tabular-nums"
            >{tasks.counts.today}</span
          >
        {/if}
      </span>
      {item.label}
    </a>
  {/each}
</nav>
