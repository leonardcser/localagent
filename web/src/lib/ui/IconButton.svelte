<script lang="ts">
import type { HTMLButtonAttributes } from "svelte/elements";
import { cn } from "./cn.ts";
import Tooltip from "./Tooltip.svelte";
import {
  type ControlSize,
  controlSquare,
  type IconComponent,
} from "./types.ts";

let {
  icon: Icon,
  label,
  shortcut,
  size = "md",
  variant = "ghost",
  pressed,
  tooltip = true,
  class: className,
  ...rest
}: HTMLButtonAttributes & {
  icon: IconComponent;
  /** Accessible name, also shown as the tooltip. */
  label: string;
  shortcut?: string;
  size?: ControlSize;
  variant?: "ghost" | "secondary" | "primary";
  pressed?: boolean;
  tooltip?: boolean;
} = $props();

const variants = {
  ghost: "text-fg-muted hover:bg-hover hover:text-fg",
  secondary:
    "bg-fill text-fg hover:bg-fill-strong shadow-[inset_0_0_0_1px_var(--color-border)]",
  primary: "bg-fg text-bg hover:bg-fg/90",
};

// A menu or popover trigger: its tooltip would sit on the open panel and take
// the Escape meant for it.
let expanded = $derived(String(rest["aria-expanded"]) === "true");

let classes = $derived(
  cn(
    "inline-flex shrink-0 select-none items-center justify-center rounded-md transition-colors duration-100 disabled:pointer-events-none disabled:opacity-40",
    controlSquare[size],
    variants[variant],
    pressed && "bg-fill-strong text-fg",
    className,
  ),
);
</script>

{#snippet button(props: Record<string, unknown>)}
  <button
    type="button"
    aria-label={label}
    aria-pressed={pressed}
    {...props}
    {...rest}
    class={classes}
  >
    <Icon class="size-icon" strokeWidth={1.75} />
  </button>
{/snippet}

{#if tooltip}
  <Tooltip {label} {shortcut} disabled={expanded}>
    {#snippet trigger({ props })}{@render button(props)}{/snippet}
  </Tooltip>
{:else}
  {@render button({})}
{/if}
