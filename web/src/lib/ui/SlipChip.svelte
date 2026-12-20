<script lang="ts">
import type { Snippet } from "svelte";
import { cn } from "./cn.ts";

let {
  urgent = false,
  class: className,
  children,
}: {
  /** It needs a decision now, not just a note. */
  urgent?: boolean;
  class?: string;
  children: Snippet;
} = $props();
</script>

<!-- The one mark for what slipped: a missed habit or a postponed task. -->
<span class={cn(
  "inline-flex h-4.5 shrink-0 items-center gap-1 rounded-full px-1.5 text-xs font-medium whitespace-nowrap tabular-nums",
  urgent ? "bg-streak/14 text-streak" : "bg-fill text-fg-muted",
  className,
)}>{@render children()}</span>
