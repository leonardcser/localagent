<script lang="ts">
import { Popover } from "bits-ui";
import type { Snippet } from "svelte";
import { cn } from "./cn.ts";
import { floatingSurface } from "./menu.ts";

let {
  open = $bindable(false),
  align = "start",
  class: className,
  oncommit,
  trigger,
  children,
}: {
  open?: boolean;
  align?: "start" | "center" | "end";
  class?: string;
  /**
   * Applies what was typed when the popover closes, except by Escape,
   * which discards it. Choices apply as they are picked.
   */
  oncommit?: () => void;
  trigger: Snippet<[{ props: Record<string, unknown> }]>;
  children: Snippet;
} = $props();

let escaped = false;
</script>

<Popover.Root
  bind:open
  onOpenChange={(next) => {
    if (!next && !escaped) oncommit?.();
    escaped = false;
  }}
>
  <Popover.Trigger>
    {#snippet child({ props })}{@render trigger({ props })}{/snippet}
  </Popover.Trigger>
  <Popover.Portal>
    <Popover.Content
      {align}
      sideOffset={4}
      collisionPadding={8}
      onEscapeKeydown={() => (escaped = true)}
      class={cn(floatingSurface, "max-w-[calc(100vw-1rem)] p-2", className)}
    >
      {@render children()}
    </Popover.Content>
  </Popover.Portal>
</Popover.Root>
