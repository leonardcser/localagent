<script lang="ts">
import { Tooltip } from "bits-ui";
import type { Snippet } from "svelte";
import Kbd from "./Kbd.svelte";

let {
  label,
  shortcut,
  side = "bottom",
  trigger,
}: {
  label: string;
  shortcut?: string;
  side?: "top" | "bottom" | "left" | "right";
  /** Renders the trigger element; spread `props` onto it. */
  trigger: Snippet<[{ props: Record<string, unknown> }]>;
} = $props();
</script>

<Tooltip.Root>
  <Tooltip.Trigger>
    {#snippet child({ props })}
      {@render trigger({ props })}
    {/snippet}
  </Tooltip.Trigger>
  <Tooltip.Portal>
    <Tooltip.Content
      {side}
      sideOffset={6}
      class="z-50 flex items-center gap-2 rounded-sm bg-raised px-2 py-1 text-sm text-fg shadow-float touch:hidden"
    >
      {label}
      {#if shortcut}<Kbd keys={shortcut} />{/if}
    </Tooltip.Content>
  </Tooltip.Portal>
</Tooltip.Root>
