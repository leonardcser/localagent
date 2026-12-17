<script lang="ts">
import { DropdownMenu } from "bits-ui";
import { cn } from "./cn.ts";
import Kbd from "./Kbd.svelte";
import { menuItem } from "./menu.ts";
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
    menuItem,
    danger ? "text-danger data-[highlighted]:bg-danger/12" : "text-fg",
  )}
>
  {#if Icon}
    <Icon class={cn("size-icon", danger ? "" : "text-fg-muted")} strokeWidth={1.75} />
  {/if}
  <span class="flex-1">{label}</span>
  {#if shortcut}<Kbd keys={shortcut} />{/if}
</DropdownMenu.Item>
