<script lang="ts">
import { DropdownMenu } from "bits-ui";
import { cn } from "./cn.ts";
import Kbd from "./Kbd.svelte";
import type { IconComponent } from "./types.ts";

// One item for dropdown and context menus (bits-ui shares the Menu item).
let {
  label,
  icon: Icon,
  shortcut,
  danger = false,
  disabled = false,
  onSelect,
}: {
  label: string;
  icon?: IconComponent;
  shortcut?: string;
  danger?: boolean;
  disabled?: boolean;
  onSelect: () => void;
} = $props();
</script>

<DropdownMenu.Item
  {disabled}
  {onSelect}
  class={cn(
    "flex h-ctl-sm select-none items-center gap-2 rounded-sm px-2 text-base outline-none data-[disabled]:opacity-40 touch:h-ctl-md",
    danger
      ? "text-danger data-[highlighted]:bg-danger/12"
      : "text-fg data-[highlighted]:bg-selected",
  )}
>
  {#if Icon}
    <Icon class={cn("size-icon", danger ? "" : "text-fg-muted")} strokeWidth={1.75} />
  {/if}
  <span class="flex-1">{label}</span>
  {#if shortcut}<Kbd keys={shortcut} />{/if}
</DropdownMenu.Item>
