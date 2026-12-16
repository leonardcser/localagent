<script lang="ts">
import type { Snippet } from "svelte";
import { cn } from "./cn.ts";

let {
  label,
  class: className,
  children,
  ...rest
}: {
  label?: string;
  class?: string;
  children: Snippet;
  [attr: `data-${string}`]: string | undefined;
} = $props();
</script>

<!-- Rows align their text with the page gutter; their hover fill bleeds 8px out. -->
<div
  role="list"
  aria-label={label}
  {...rest}
  class={cn("flex flex-col px-[calc(var(--spacing-gutter)-0.5rem)]", className)}
>
  {@render children()}
</div>
