<script lang="ts">
import type { Snippet } from "svelte";
import { cn } from "./cn.ts";

let {
  label,
  class: className,
  children,
}: { label: string; class?: string; children: Snippet } = $props();
</script>

<!-- A row of same-height controls. Use gap-1 inside; wrap groups in another
     Toolbar or a div with gap-1 and separate them with ToolbarDivider. -->
<div role="toolbar" aria-label={label} class={cn("flex items-center gap-1", className)}>
  {@render children()}
</div>
