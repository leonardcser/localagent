<script lang="ts">
import type { Snippet } from "svelte";
import type { HTMLButtonAttributes } from "svelte/elements";
import { cn } from "./cn.ts";
import {
  type ControlSize,
  controlHeight,
  type IconComponent,
} from "./types.ts";

type Variant = "primary" | "secondary" | "ghost" | "danger" | "focus";

let {
  variant = "secondary",
  size = "md",
  icon: Icon,
  href,
  class: className,
  children,
  ...rest
}: HTMLButtonAttributes & {
  variant?: Variant;
  size?: ControlSize;
  icon?: IconComponent;
  href?: string;
  children?: Snippet;
} = $props();

const variants: Record<Variant, string> = {
  primary: "bg-fg text-bg hover:bg-fg/90",
  secondary:
    "bg-fill text-fg hover:bg-fill-strong shadow-[inset_0_0_0_1px_var(--color-border)]",
  ghost: "text-fg-muted hover:bg-hover hover:text-fg",
  danger: "bg-danger/12 text-danger hover:bg-danger/18",
  focus: "bg-focus text-bg hover:bg-focus/90",
};

let classes = $derived(
  cn(
    "inline-flex shrink-0 select-none items-center justify-center gap-1.5 whitespace-nowrap rounded-md font-medium transition-colors duration-100 disabled:pointer-events-none disabled:opacity-40",
    controlHeight[size],
    size === "sm"
      ? "px-2.5 text-sm"
      : size === "md"
        ? "px-3 text-base"
        : "px-4 text-base",
    variants[variant],
    className,
  ),
);
</script>

{#if href}
  <a {href} class={classes}>
    {#if Icon}<Icon class="size-icon -ml-0.5" strokeWidth={1.75} />{/if}
    {@render children?.()}
  </a>
{:else}
  <button type="button" class={classes} {...rest}>
    {#if Icon}<Icon class="size-icon -ml-0.5" strokeWidth={1.75} />{/if}
    {@render children?.()}
  </button>
{/if}
