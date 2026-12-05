<script lang="ts">
import { cn } from "./cn.ts";

let { class: className }: { class?: string } = $props();
</script>

<span
  role="status"
  aria-label="Loading"
  class={cn(
    "inline-block size-4 animate-spin rounded-full border-2 border-fill-strong border-t-fg-muted",
    className,
  )}
></span>
