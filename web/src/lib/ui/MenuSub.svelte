<script lang="ts">
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import { DropdownMenu } from "bits-ui";
import type { Snippet } from "svelte";
import { cn } from "./cn.ts";
import { menuContent } from "./menu.ts";
import type { IconComponent } from "./types.ts";

// A submenu for dropdown and context menus (bits-ui shares the Menu parts).
let {
  label,
  icon: Icon,
  hint,
  class: className,
  children,
}: {
  label: string;
  icon?: IconComponent;
  /** Muted current value on the right ("Tomorrow"). */
  hint?: string;
  /** Content class, e.g. "p-2" for a calendar. */
  class?: string;
  children: Snippet;
} = $props();
</script>

<DropdownMenu.Sub>
  <DropdownMenu.SubTrigger
    class="flex h-ctl-sm select-none items-center gap-2 rounded-sm px-2 text-base text-fg outline-none data-[highlighted]:bg-selected data-[state=open]:bg-selected touch:h-ctl-md"
  >
    {#if Icon}<Icon class="size-icon text-fg-muted" strokeWidth={1.75} />{/if}
    <span class="flex-1">{label}</span>
    {#if hint}<span class="text-sm text-fg-subtle">{hint}</span>{/if}
    <ChevronRight class="size-3.5 text-fg-subtle" strokeWidth={2} />
  </DropdownMenu.SubTrigger>
  <DropdownMenu.Portal>
    <!-- Narrower than its menu, so both fit side by side on a phone. -->
    <DropdownMenu.SubContent sideOffset={6} collisionPadding={8} class={cn(menuContent, "min-w-36", className)}>
      {@render children()}
    </DropdownMenu.SubContent>
  </DropdownMenu.Portal>
</DropdownMenu.Sub>
