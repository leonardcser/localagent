<script lang="ts">
import { cn } from "./cn.ts";

let { class: className, style }: { class?: string; style?: string } = $props();
</script>

<span aria-hidden="true" {style} class={cn("block animate-pulse rounded-sm bg-fill", className)}></span>
