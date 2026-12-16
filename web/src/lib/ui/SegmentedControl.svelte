<script lang="ts" generics="T extends string">
import { cn } from "./cn.ts";
import { segmentItem, segmentTrack } from "./segment.ts";
import {
  type ControlSize,
  controlHeight,
  type IconComponent,
} from "./types.ts";

let {
  value = $bindable(),
  options,
  label,
  onenter,
  size = "md",
  class: className,
}: {
  value: T;
  options: { value: T; label: string; icon?: IconComponent }[];
  /** Accessible name of the group. */
  label: string;
  onenter?: () => void;
  size?: ControlSize;
  class?: string;
} = $props();

let buttons: HTMLButtonElement[] = $state([]);

function onkeydown(e: KeyboardEvent, i: number) {
  if (e.key === "Enter" && !e.isComposing && onenter) {
    e.preventDefault();
    onenter();
    return;
  }
  const step = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
  if (!step) return;
  e.preventDefault();
  const next = (i + step + options.length) % options.length;
  value = options[next].value;
  buttons[next]?.focus();
}
</script>

<div
  role="radiogroup"
  aria-label={label}
  class={cn(segmentTrack, controlHeight[size], className)}
>
  {#each options as opt, i (opt.value)}
    {@const active = opt.value === value}
    <button
      bind:this={buttons[i]}
      type="button"
      role="radio"
      aria-checked={active}
      tabindex={active ? 0 : -1}
      class={segmentItem(active, size === "sm")}
      onclick={() => (value = opt.value)}
      onkeydown={(e) => onkeydown(e, i)}
    >
      {#if opt.icon}<opt.icon class="size-icon" strokeWidth={1.75} />{/if}
      {opt.label}
    </button>
  {/each}
</div>
