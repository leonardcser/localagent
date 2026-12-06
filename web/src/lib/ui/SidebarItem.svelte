<script lang="ts">
import { cn } from "./cn.ts";
import type { IconComponent } from "./types.ts";

let {
  href,
  label,
  icon: Icon,
  count,
  active = false,
  dot = false,
  depth = 0,
  disclosure = false,
}: {
  href: string;
  label: string;
  icon?: IconComponent;
  /** Right-aligned number (open tasks); hidden when 0. */
  count?: number;
  active?: boolean;
  /** Unread marker, shown instead of the count. */
  dot?: boolean;
  /** Nesting level in a tree (areas). */
  depth?: number;
  /** Leave room at the end for a disclosure button drawn over the row. */
  disclosure?: boolean;
} = $props();
</script>

<a
  {href}
  aria-current={active ? "page" : undefined}
  class={cn(
    "flex h-ctl-sm items-center gap-2 rounded-md text-base transition-colors duration-100 focus-inset touch:h-ctl-md",
    active ? "bg-selected text-fg" : "text-fg-muted hover:bg-hover hover:text-fg",
    disclosure ? "pr-8 touch:pr-9" : "pr-2",
  )}
  style:padding-left="{8 + depth * 16}px"
>
  {#if Icon}
    <Icon
      class={cn("size-icon shrink-0", active ? "text-accent" : "text-fg-subtle")}
      strokeWidth={1.75}
    />
  {/if}
  <span class="min-w-0 flex-1 truncate">{label}</span>
  {#if dot}
    <span class="size-2 rounded-full bg-accent" aria-label="unread"></span>
  {:else if count}
    <span class="text-sm tabular-nums text-fg-subtle">{count}</span>
  {/if}
</a>
