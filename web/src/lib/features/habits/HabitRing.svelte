<script lang="ts">
import type { Snippet } from "svelte";
import { cn } from "#lib/ui/cn.ts";

let {
  value,
  slip = false,
  segments = 0,
  color = "var(--color-habit-fill)",
  class: className,
  children,
}: {
  /** Completed share of the goal, 0 to 1. A full ring becomes a green disc. */
  value: number;
  /** A slip on a habit to avoid: a red disc. */
  slip?: boolean;
  /** Splits the ring into this many parts that fill one by one. */
  segments?: number;
  /** The progress toward the goal; done and slipped have their own colors. */
  color?: string;
  class?: string;
  children?: Snippet;
} = $props();
let full = $derived(slip || value >= 1);
// In the circle's path length of 100: each part, and the gap between parts.
let part = $derived(100 / segments);
let gap = $derived(Math.min(6, part * 0.35));
let filled = $derived(Math.floor(value * segments + 1e-9));
</script>

<!-- The one completion mark for habits: check-ins, days, weeks and months. -->
<span style:--ring={color} class={cn("relative grid shrink-0 place-items-center rounded-full tabular-nums", className)}>
  {#if full}
    <span class="absolute inset-0 rounded-full {slip ? 'bg-danger' : 'bg-habit-fill'}"></span>
  {:else}
    <svg class="absolute inset-0 size-full -rotate-90" viewBox="0 0 24 24" fill="none" stroke-width="2" aria-hidden="true">
      {#if segments > 1}
        {#each { length: segments }, i}
          <circle cx="12" cy="12" r="11" pathLength="100" stroke-dasharray="{part - gap} {100 - part + gap}"
            stroke-dashoffset={-(i * part + gap / 2)}
            class="transition-[stroke] duration-150 {i < filled ? 'stroke-(--ring)' : 'stroke-(--track,var(--color-border-strong))'}" />
        {/each}
      {:else}
        <circle cx="12" cy="12" r="11" class="stroke-(--track,var(--color-border-strong)) transition-[stroke] duration-100" />
        {#if value > 0}
          <circle cx="12" cy="12" r="11" stroke="var(--ring)" pathLength="100" stroke-dasharray="100" stroke-linecap="round"
            stroke-dashoffset={100 - 100 * value} class="transition-[stroke-dashoffset] duration-300 ease-out" />
        {/if}
      {/if}
    </svg>
  {/if}
  {#if children}<span class="absolute inset-0 grid place-items-center {full ? 'text-accent-fg' : ''}">{@render children()}</span>{/if}
</span>
