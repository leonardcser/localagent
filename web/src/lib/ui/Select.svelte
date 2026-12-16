<script lang="ts">
import ChevronsUpDown from "@lucide/svelte/icons/chevrons-up-down";
import type { Snippet } from "svelte";
import type { HTMLSelectAttributes } from "svelte/elements";
import { cn } from "./cn.ts";
import { fieldId } from "./field.ts";
import { type ControlSize, controlHeight } from "./types.ts";

let {
  value = $bindable(),
  id = fieldId(),
  size = "md",
  class: className,
  children,
  ...rest
}: Omit<HTMLSelectAttributes, "size"> & {
  value?: string;
  size?: ControlSize;
  /** The `<option>` elements. */
  children: Snippet;
} = $props();
</script>

<!-- The native select, for its platform picker, dressed like an Input. -->
<div class={cn("control-well relative flex min-w-0", controlHeight[size], className)}>
  <select
    bind:value
    {id}
    class="h-full w-full min-w-0 appearance-none truncate bg-transparent pr-8 pl-2.5 text-base text-fg outline-none disabled:text-fg-muted"
    {...rest}
  >
    {@render children()}
  </select>
  <ChevronsUpDown
    class="pointer-events-none absolute top-1/2 right-2.5 size-icon -translate-y-1/2 text-fg-subtle"
    strokeWidth={1.75}
  />
</div>
