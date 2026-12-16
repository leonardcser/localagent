<script lang="ts">
import type { Snippet } from "svelte";
import { cn } from "./cn.ts";
import Tooltip from "./Tooltip.svelte";
import type { IconComponent } from "./types.ts";

let {
  href,
  label,
  icon: Icon,
  mark,
  iconColor,
  count,
  active = false,
  dot = false,
  depth = 0,
  disclosure = false,
  compact = false,
  trailing,
}: {
  href: string;
  label: string;
  icon?: IconComponent;
  /** Drawn instead of the icon (a project's picture). */
  mark?: Snippet;
  /** Icon color (an area's color); the default follows the active state. */
  iconColor?: string;
  /** Right-aligned number (open tasks); hidden when 0. */
  count?: number;
  active?: boolean;
  /** Unread marker, shown instead of the count. */
  dot?: boolean;
  /** Nesting level in a tree (areas). */
  depth?: number;
  /** Leave room at the end for a disclosure button drawn over the row. */
  disclosure?: boolean;
  /** The icon rail: the icon alone, the label in a tooltip. */
  compact?: boolean;
  /** Right-aligned mark instead of a count (a progress ring). */
  trailing?: Snippet;
} = $props();
</script>

{#snippet link(props: Record<string, unknown>)}
  <a
    {...props}
    {href}
    aria-current={active ? "page" : undefined}
    aria-label={compact ? label : undefined}
    class={cn(
      "relative flex h-ctl-sm select-none items-center gap-2 rounded-md text-base active:bg-selected focus-inset touch:h-ctl-md",
      active ? "bg-selected text-fg" : "text-fg-muted hover:bg-hover hover:text-fg",
      compact ? "justify-center" : disclosure ? "pr-8 touch:pr-9" : "pr-2",
    )}
    style:padding-left={compact ? undefined : `${8 + depth * 16}px`}
  >
    {#if mark}
      {@render mark()}
    {:else if Icon}
      <Icon
        class={cn("size-icon shrink-0", !iconColor && (active ? "text-accent" : "text-fg-subtle"))}
        style={iconColor ? `color: ${iconColor}` : undefined}
        strokeWidth={1.75}
      />
    {/if}
    {#if compact}
      {#if dot}<span class="absolute top-1 right-1.5 size-1.5 rounded-full bg-accent" aria-label="unread"></span>{/if}
    {:else}
      <span class="min-w-0 flex-1 truncate">{label}</span>
      {#if dot}
        <span class="size-2 rounded-full bg-accent" aria-label="unread"></span>
      {:else if trailing}
        {@render trailing()}
      {:else if count}
        <span class="text-sm tabular-nums text-fg-subtle">{count}</span>
      {/if}
    {/if}
  </a>
{/snippet}

{#if compact}
  <Tooltip label={count ? `${label} · ${count}` : label} side="right">
    {#snippet trigger({ props })}{@render link(props)}{/snippet}
  </Tooltip>
{:else}
  {@render link({})}
{/if}
