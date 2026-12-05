<script lang="ts">
import type { Snippet } from "svelte";
import { cn } from "./cn.ts";

let {
  label,
  class: className,
  children,
}: { label?: string; class?: string; children: Snippet } = $props();
</script>

<!-- Rows align their text with the page gutter; their hover fill bleeds 8px out. -->
<div
  role="list"
  aria-label={label}
  class={cn("flex flex-col px-[calc(var(--spacing-gutter)-0.5rem)]", className)}
>
  {@render children()}
</div>
