<script lang="ts">
import { cn } from "./cn.ts";

let {
  label,
  action,
  tone,
  onclick,
  class: className,
}: {
  /** What is missing. */
  label: string;
  /** The verb that fills it. */
  action: string;
  tone: "goal" | "focus";
  onclick: () => void;
  class?: string;
} = $props();
</script>

<!-- A dashed slot inviting the one step that fills it. -->
<button type="button" class={cn("flex w-full items-center justify-between gap-3 rounded-lg border border-dashed border-border-strong px-3 py-2.5 text-left text-sm text-fg-muted transition-colors hover:bg-hover hover:text-fg", className)} {onclick}>
  <span>{label}</span><span class={cn("font-medium", tone === "goal" ? "text-goal" : "text-focus")}>{action}</span>
</button>
