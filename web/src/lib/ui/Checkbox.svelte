<script lang="ts">
import Check from "@lucide/svelte/icons/check";
import { cn } from "./cn.ts";

let {
  checked,
  progress = false,
  label,
  onchange,
  class: className,
}: {
  checked: boolean;
  /** In progress: an accent ring with a center dot. */
  progress?: boolean;
  /** Accessible name, e.g. "Complete Pay rent". */
  label: string;
  onchange: (checked: boolean) => void;
  class?: string;
} = $props();
</script>

<button
  type="button"
  role="checkbox"
  aria-checked={checked}
  aria-label={label}
  class={cn(
    "group relative flex size-4.5 shrink-0 items-center justify-center rounded-full transition-[background,box-shadow] duration-150 ease-out touch:size-5.5",
    "before:absolute before:-inset-2 before:content-['']",
    checked
      ? "bg-fg-subtle text-bg"
      : progress
        ? "text-transparent shadow-[inset_0_0_0_1.5px_var(--color-accent)] hover:text-accent"
        : "text-transparent shadow-[inset_0_0_0_1.5px_var(--color-fg-subtle)] hover:text-fg-subtle",
    className,
  )}
  onclick={(e) => {
    e.stopPropagation();
    onchange(!checked);
  }}
>
  {#if progress && !checked}
    <span class="size-2 rounded-full bg-accent group-hover:hidden touch:size-2.5"></span>
  {/if}
  <Check class={cn("size-3 touch:size-3.5", progress && !checked && "hidden group-hover:block")} strokeWidth={3} />
</button>
