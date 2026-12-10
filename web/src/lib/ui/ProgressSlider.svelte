<script lang="ts">
import { cn } from "./cn.ts";

// A percentage slider: a thin accent bar over a native range input, which
// keeps keyboard and screen reader support.
let {
  value = $bindable(0),
  label,
  step = 5,
  muted = false,
  oncommit,
  class: className,
}: {
  value?: number;
  /** Accessible name. */
  label: string;
  step?: number;
  /** Not set yet: the bar and thumb are grey. */
  muted?: boolean;
  /** Fires once the user lets go (or after a keyboard step). */
  oncommit: (value: number) => void;
  class?: string;
} = $props();
</script>

<div
  class={cn(
    "relative flex h-ctl-sm items-center rounded-sm px-1.5 outline-offset-2 has-[:focus-visible]:outline-2 has-[:focus-visible]:outline-accent touch:h-ctl-md",
    className,
  )}
>
  <div class="relative h-1.5 w-full rounded-full bg-fill-strong">
    <div
      class={cn("h-full rounded-full transition-[width] duration-75", muted ? "bg-fg-subtle/40" : "bg-accent")}
      style:width="{value}%"
    ></div>
    <div
      class={cn(
        "absolute top-1/2 size-3.5 -translate-x-1/2 -translate-y-1/2 rounded-full bg-raised shadow-[0_0_0_1.5px_var(--color-accent),0_1px_2px_oklch(0_0_0/0.2)] transition-[left] duration-75",
        muted && "shadow-[0_0_0_1.5px_var(--color-fg-subtle),0_1px_2px_oklch(0_0_0/0.2)]",
      )}
      style:left="{value}%"
    ></div>
  </div>
  <input
    type="range"
    min="0"
    max="100"
    {step}
    bind:value
    aria-label={label}
    aria-valuetext="{value}%"
    class="absolute inset-0 w-full cursor-pointer opacity-0"
    onchange={() => oncommit(value)}
  />
</div>
