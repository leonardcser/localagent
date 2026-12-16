<script lang="ts" generics="T">
import { cn } from "./cn.ts";
import { segmentItem, segmentTrack } from "./segment.ts";
import { type ControlSize, controlHeight } from "./types.ts";

let {
  value = $bindable(),
  options,
  label,
  size = "md",
  class: className,
}: {
  value: T[];
  options: { value: T; label: string }[];
  /** Accessible name of the group. */
  label: string;
  size?: ControlSize;
  class?: string;
} = $props();

function toggle(v: T) {
  value = value.includes(v) ? value.filter((x) => x !== v) : [...value, v];
}
</script>

<!-- A segmented control where any number of segments can be on. -->
<div role="group" aria-label={label} class={cn(segmentTrack, "flex", controlHeight[size], className)}>
  {#each options as opt (opt.value)}
    {@const on = value.includes(opt.value)}
    <button
      type="button"
      aria-pressed={on}
      class={cn(segmentItem(on, size === "sm"), "px-0")}
      onclick={() => toggle(opt.value)}
    >
      {opt.label}
    </button>
  {/each}
</div>
