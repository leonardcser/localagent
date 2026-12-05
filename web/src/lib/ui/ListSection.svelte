<script lang="ts">
import type { Snippet } from "svelte";
import { cn } from "./cn.ts";

let {
  title,
  count,
  tone = "default",
  actions,
  class: className,
  children,
}: {
  title: string;
  count?: number;
  tone?: "default" | "danger" | "accent";
  actions?: Snippet;
  class?: string;
  children: Snippet;
} = $props();

const tones = {
  default: "text-fg",
  danger: "text-danger",
  accent: "text-accent",
};
</script>

<section class={cn("pt-5 first:pt-2", className)}>
  <header
    class="mx-gutter flex h-ctl-md items-center gap-2 border-b border-border"
  >
    <h2 class={cn("text-base font-semibold", tones[tone])}>{title}</h2>
    {#if count !== undefined}
      <span class="text-sm tabular-nums text-fg-subtle">{count}</span>
    {/if}
    {#if actions}<div class="ml-auto flex items-center gap-1">{@render actions()}</div>{/if}
  </header>
  <div class="pt-1">{@render children()}</div>
</section>
