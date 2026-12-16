<script lang="ts">
import type { Snippet } from "svelte";
import type { HTMLAttributes } from "svelte/elements";
import { cn } from "./cn.ts";

let {
  as = "div",
  class: className,
  children,
  ...rest
}: HTMLAttributes<HTMLElement> & {
  as?: "div" | "section" | "article";
  children: Snippet;
} = $props();
</script>

<svelte:element this={as} class={cn("rounded-xl bg-fill/60 p-4 shadow-[inset_0_0_0_1px_var(--color-border)]", className)} {...rest}>
  {@render children()}
</svelte:element>
