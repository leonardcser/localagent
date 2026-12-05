<script lang="ts">
import { Popover } from "bits-ui";
import type { Snippet } from "svelte";
import { cn } from "./cn.ts";
import { floatingSurface } from "./menu.ts";

let {
  open = $bindable(false),
  align = "start",
  class: className,
  trigger,
  children,
}: {
  open?: boolean;
  align?: "start" | "center" | "end";
  class?: string;
  trigger: Snippet<[{ props: Record<string, unknown> }]>;
  children: Snippet;
} = $props();
</script>

<Popover.Root bind:open>
  <Popover.Trigger>
    {#snippet child({ props })}{@render trigger({ props })}{/snippet}
  </Popover.Trigger>
  <Popover.Portal>
    <Popover.Content {align} sideOffset={4} class={cn(floatingSurface, "p-2", className)}>
      {@render children()}
    </Popover.Content>
  </Popover.Portal>
</Popover.Root>
