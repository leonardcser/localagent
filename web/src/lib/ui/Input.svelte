<script lang="ts">
import type { HTMLInputAttributes } from "svelte/elements";
import { cn } from "./cn.ts";
import {
  type ControlSize,
  controlHeight,
  type IconComponent,
} from "./types.ts";

let {
  value = $bindable(""),
  ref = $bindable(),
  size = "md",
  icon: Icon,
  class: className,
  ...rest
}: Omit<HTMLInputAttributes, "size"> & {
  value?: string;
  ref?: HTMLInputElement;
  size?: ControlSize;
  icon?: IconComponent;
} = $props();
</script>

<label
  class={cn(
    "flex min-w-0 items-center gap-2 rounded-md bg-fill px-2.5 text-base text-fg shadow-[inset_0_0_0_1px_var(--color-border)] transition-shadow focus-within:shadow-[inset_0_0_0_1px_var(--color-accent),0_0_0_3px_var(--color-selected)]",
    controlHeight[size],
    className,
  )}
>
  {#if Icon}<Icon class="size-icon shrink-0 text-fg-subtle" strokeWidth={1.75} />{/if}
  <input
    bind:this={ref}
    bind:value
    class="h-full min-w-0 flex-1 bg-transparent outline-none placeholder:text-fg-subtle"
    {...rest}
  />
</label>
