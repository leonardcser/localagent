<script lang="ts" generics="T extends string">
import { cn } from "./cn.ts";
import {
  type ControlSize,
  controlHeight,
  type IconComponent,
} from "./types.ts";

let {
  value = $bindable(),
  options,
  label,
  size = "md",
  class: className,
}: {
  value: T;
  options: { value: T; label: string; icon?: IconComponent }[];
  /** Accessible name of the group. */
  label: string;
  size?: ControlSize;
  class?: string;
} = $props();

let buttons: HTMLButtonElement[] = $state([]);

function onkeydown(e: KeyboardEvent, i: number) {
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
  class={cn("inline-flex items-stretch gap-0.5 rounded-md bg-fill p-0.5", controlHeight[size], className)}
>
  {#each options as opt, i (opt.value)}
    {@const active = opt.value === value}
    <button
      bind:this={buttons[i]}
      type="button"
      role="radio"
      aria-checked={active}
      tabindex={active ? 0 : -1}
      class={cn(
        "inline-flex flex-1 items-center justify-center gap-1.5 whitespace-nowrap rounded-sm px-2.5 font-medium transition-colors duration-100",
        size === "sm" ? "text-sm" : "text-base",
        active
          ? "bg-raised text-fg shadow-[0_0_0_1px_var(--color-border),0_1px_2px_oklch(0_0_0/0.15)]"
          : "text-fg-muted hover:text-fg",
      )}
      onclick={() => (value = opt.value)}
      onkeydown={(e) => onkeydown(e, i)}
    >
      {#if opt.icon}<opt.icon class="size-icon" strokeWidth={1.75} />{/if}
      {opt.label}
    </button>
  {/each}
</div>
