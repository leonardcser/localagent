<script lang="ts">
import Check from "@lucide/svelte/icons/check";
import { DropdownMenu } from "bits-ui";
import type { Snippet } from "svelte";
import { cn } from "./cn.ts";
import { menuItem } from "./menu.ts";

// One of several choices, inside a bits-ui RadioGroup.
let {
  value,
  label,
  closeOnSelect = true,
  leading,
  trailing,
}: {
  value: string;
  label: string;
  closeOnSelect?: boolean;
  /** Before the label, such as a color dot. */
  leading?: Snippet;
  /** On the right, such as a legend. */
  trailing?: Snippet;
} = $props();
</script>

<DropdownMenu.RadioItem {value} {closeOnSelect} class={cn(menuItem, "text-fg")}>
  {#snippet children({ checked })}
    <Check class={cn("size-icon shrink-0 text-accent", !checked && "invisible")} strokeWidth={2} />
    {@render leading?.()}
    <span class="min-w-0 flex-1 truncate">{label}</span>
    {@render trailing?.()}
  {/snippet}
</DropdownMenu.RadioItem>
