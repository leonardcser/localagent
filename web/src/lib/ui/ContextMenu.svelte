<script lang="ts">
import { ContextMenu } from "bits-ui";
import type { Snippet } from "svelte";
import { menuContent } from "./menu.ts";

let {
  menu,
  children,
}: {
  /** MenuItem and MenuSeparator children, shown on right click / long press. */
  menu: Snippet;
  children: Snippet;
} = $props();
</script>

<ContextMenu.Root>
  <ContextMenu.Trigger class="contents">{@render children()}</ContextMenu.Trigger>
  <ContextMenu.Portal>
    <ContextMenu.Content class={menuContent}>{@render menu()}</ContextMenu.Content>
  </ContextMenu.Portal>
</ContextMenu.Root>
