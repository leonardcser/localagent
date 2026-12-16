<script lang="ts">
import type { Snippet } from "svelte";
import type { IconComponent } from "./types.ts";

let {
  icon: Icon,
  title,
  description,
  children,
}: {
  icon?: IconComponent;
  title: string;
  description?: string;
  /** Optional single action, usually a Button. */
  children?: Snippet;
} = $props();
</script>

<div class="flex flex-1 flex-col items-center justify-center gap-1 px-gutter py-16 text-center">
  {#if Icon}<Icon class="mb-2 size-8 text-fg-subtle" strokeWidth={1.5} />{/if}
  <p class="text-base font-medium text-fg">{title}</p>
  {#if description}<p class="max-w-72 text-sm text-fg-subtle">{description}</p>{/if}
  {#if children}<div class="mt-3">{@render children()}</div>{/if}
</div>
