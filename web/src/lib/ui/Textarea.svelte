<script lang="ts">
import type { HTMLTextareaAttributes } from "svelte/elements";
import { cn } from "./cn.ts";
import { fieldId } from "./field.ts";

let {
  value = $bindable(""),
  ref = $bindable(),
  id = fieldId(),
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
  {id}
  rows="1"
  class={cn(
    "block w-full resize-none text-base text-fg outline-none placeholder:text-fg-subtle",
    className,
  )}
  {...rest}
></textarea>
