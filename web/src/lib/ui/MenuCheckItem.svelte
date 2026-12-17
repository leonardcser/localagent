<script lang="ts">
import Check from "@lucide/svelte/icons/check";
import Minus from "@lucide/svelte/icons/minus";
import { DropdownMenu } from "bits-ui";
import { cn } from "./cn.ts";
import Kbd from "./Kbd.svelte";
import { menuItem } from "./menu.ts";

// A checkable item for dropdown and context menus. Indeterminate: some of
// the selected tasks have it.
let {
  label,
  checked,
  indeterminate = false,
  shortcut,
  hint,
  closeOnSelect = true,
  onSelect,
}: {
  label: string;
  checked: boolean;
  indeterminate?: boolean;
  shortcut?: string;
  /** Muted text on the right ("3"). */
  hint?: string;
  /** False for lists where several items are toggled in a row (tags). */
  closeOnSelect?: boolean;
  onSelect: () => void;
} = $props();
</script>

<!-- The caller owns `checked`: bits-ui must not flip it as well. -->
<DropdownMenu.CheckboxItem
  bind:checked={() => checked, () => {}}
  {indeterminate}
  {closeOnSelect}
  {onSelect}
  class={cn(menuItem, "text-fg")}
>
  {#if indeterminate}
    <Minus class="size-icon shrink-0 text-accent" strokeWidth={2} />
  {:else}
    <Check class={cn("size-icon shrink-0 text-accent", !checked && "invisible")} strokeWidth={2} />
  {/if}
  <span class="min-w-0 flex-1 truncate">{label}</span>
  {#if hint}<span class="shrink-0 text-sm text-fg-subtle tabular-nums">{hint}</span>{/if}
  {#if shortcut}<Kbd keys={shortcut} />{/if}
</DropdownMenu.CheckboxItem>
