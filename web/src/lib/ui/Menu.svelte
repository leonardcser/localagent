<script lang="ts">
import { DropdownMenu } from "bits-ui";
import type { Snippet } from "svelte";
import { menuContent } from "./menu.ts";

let {
  open = $bindable(false),
  align = "end",
  trigger,
  children,
}: {
  open?: boolean;
  align?: "start" | "center" | "end";
  /** Renders the trigger; spread `props` onto a Button or IconButton. */
  trigger: Snippet<[{ props: Record<string, unknown> }]>;
  /** MenuItem and MenuSeparator children. */
  children: Snippet;
} = $props();
</script>

<DropdownMenu.Root bind:open>
  <DropdownMenu.Trigger>
    {#snippet child({ props })}{@render trigger({ props })}{/snippet}
  </DropdownMenu.Trigger>
  <DropdownMenu.Portal>
    <DropdownMenu.Content {align} sideOffset={4} collisionPadding={8} class={menuContent}>
      {@render children()}
    </DropdownMenu.Content>
  </DropdownMenu.Portal>
</DropdownMenu.Root>
