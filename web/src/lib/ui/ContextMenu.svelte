<script lang="ts">
import { ContextMenu } from "bits-ui";
import type { Snippet } from "svelte";
import { menuContent } from "./menu.ts";

let {
  open = $bindable(false),
  onOpenChange,
  disabled = false,
  menu,
  children,
}: {
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  /** Leaves right click and long press to the browser. */
  disabled?: boolean;
  /** MenuItem and MenuSeparator children, shown on right click / long press. */
  menu: Snippet;
  children: Snippet;
} = $props();
</script>

<ContextMenu.Root bind:open {onOpenChange}>
  <ContextMenu.Trigger {disabled} class="contents">{@render children()}</ContextMenu.Trigger>
  <ContextMenu.Portal>
    <ContextMenu.Content collisionPadding={8} class={menuContent}>{@render menu()}</ContextMenu.Content>
  </ContextMenu.Portal>
</ContextMenu.Root>
