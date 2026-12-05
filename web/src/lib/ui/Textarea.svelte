<script lang="ts">
import type { HTMLTextareaAttributes } from "svelte/elements";
import { cn } from "./cn.ts";

let {
  value = $bindable(""),
  ref = $bindable(),
  maxHeight = 200,
  class: className,
  ...rest
}: HTMLTextareaAttributes & {
  value?: string;
  ref?: HTMLTextAreaElement;
  /** Grows with its content up to this height in px, then scrolls. */
  maxHeight?: number;
} = $props();

$effect(() => {
  value;
  if (!ref) return;
  ref.style.height = "auto";
  ref.style.height = `${Math.min(ref.scrollHeight, maxHeight)}px`;
});
</script>

<textarea
  bind:this={ref}
  bind:value
  rows="1"
  class={cn(
    "block w-full resize-none bg-transparent text-base text-fg outline-none placeholder:text-fg-subtle",
    className,
  )}
  {...rest}
></textarea>
