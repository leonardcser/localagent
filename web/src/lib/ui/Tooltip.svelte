<script lang="ts" module>
import { MediaQuery } from "svelte/reactivity";

// Touch screens have no hover: a tooltip would only open on focus, unseen,
// and take the Escape meant for its sheet.
const touch = new MediaQuery("pointer: coarse");
</script>

<script lang="ts">
import { Tooltip } from "bits-ui";
import type { Snippet } from "svelte";
import Kbd from "./Kbd.svelte";

let {
  label,
  shortcut,
  side = "bottom",
  disabled = false,
  trigger,
}: {
  label: string;
  shortcut?: string;
  side?: "top" | "bottom" | "left" | "right";
  /** Hides it, as while the trigger's own menu is open over it. */
  disabled?: boolean;
  /** Renders the trigger element; spread `props` onto it. */
  trigger: Snippet<[{ props: Record<string, unknown> }]>;
} = $props();

let open = $state(false);
$effect(() => {
  if (disabled) open = false;
});
</script>

<Tooltip.Root bind:open disabled={disabled || touch.current}>
  <Tooltip.Trigger>
    {#snippet child({ props })}
      {@render trigger({ props })}
    {/snippet}
  </Tooltip.Trigger>
  <Tooltip.Portal>
    <Tooltip.Content
      {side}
      sideOffset={6}
      class="z-50 flex items-center gap-2 rounded-sm bg-raised px-2 py-1 text-sm text-fg shadow-float"
    >
      {label}
      {#if shortcut}<Kbd keys={shortcut} />{/if}
    </Tooltip.Content>
  </Tooltip.Portal>
</Tooltip.Root>
