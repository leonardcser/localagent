<script lang="ts">
import Minus from "@lucide/svelte/icons/minus";
import Plus from "@lucide/svelte/icons/plus";
import { cn } from "./cn.ts";
import { fieldId } from "./field.ts";
import { type ControlSize, controlHeight } from "./types.ts";

let {
  value = $bindable(),
  label,
  min = 0,
  max = Number.MAX_SAFE_INTEGER,
  step = 1,
  id = fieldId(),
  size = "md",
  class: className,
}: {
  value: number;
  /** Names the value for the buttons ("Decrease Amount per day"). */
  label: string;
  min?: number;
  max?: number;
  /** How far the buttons move it; typing takes any whole number. */
  step?: number;
  id?: string;
  size?: ControlSize;
  /** Sizes the whole control; buttons stay square at its height. */
  class?: string;
} = $props();

const clamp = (n: number) => Math.min(max, Math.max(min, n));

function typed(e: Event & { currentTarget: HTMLInputElement }) {
  const n = Number.parseInt(e.currentTarget.value, 10);
  if (Number.isFinite(n)) value = clamp(n);
}

const button =
  "grid aspect-square h-full shrink-0 place-items-center text-fg-muted transition-colors duration-100 hover:bg-hover hover:text-fg focus-visible:bg-fill-strong focus-visible:text-fg focus-visible:outline-none active:bg-fill disabled:pointer-events-none disabled:opacity-40";
</script>

<!-- One control: minus, the number, plus, all the same height. -->
<div class={cn("control-well flex w-36 items-stretch overflow-hidden", controlHeight[size], className)}>
  <button type="button" class={button} aria-label="Decrease {label}" disabled={value <= min} onclick={() => (value = clamp(value - step))}>
    <Minus class="size-icon" strokeWidth={2} />
  </button>
  <input
    {id}
    type="number"
    inputmode="numeric"
    {min}
    {max}
    step="1"
    value={value}
    aria-label={id ? undefined : label}
    class="min-w-0 flex-1 border-x border-border bg-transparent text-center tabular-nums outline-none"
    oninput={typed}
    onblur={(e) => (e.currentTarget.value = String(value))}
    onfocus={(e) => e.currentTarget.select()}
  />
  <button type="button" class={button} aria-label="Increase {label}" disabled={value >= max} onclick={() => (value = clamp(value + step))}>
    <Plus class="size-icon" strokeWidth={2} />
  </button>
</div>

<style>
  input {
    appearance: textfield;
    font: inherit;
  }
  input::-webkit-inner-spin-button,
  input::-webkit-outer-spin-button {
    appearance: none;
    margin: 0;
  }
</style>
