<script lang="ts">
let {
  count,
  index = $bindable(),
  label,
  description,
}: {
  count: number;
  index: number;
  label: string;
  description: string;
} = $props();

// A native slider handles the keyboard. Pointers use the full plot width,
// not the slider's inset thumb track: a mouse inspects on hover, a finger on
// tap or a sideways drag (iOS sliders only follow drags on the hidden thumb),
// while a vertical swipe still scrolls the page.
function inspect(e: PointerEvent) {
  if (e.pointerType !== "mouse" && !e.isPrimary) return;
  const { left, width } = (
    e.currentTarget as HTMLInputElement
  ).getBoundingClientRect();
  const day = Math.floor(((e.clientX - left) / width) * count);
  index = Math.max(0, Math.min(count - 1, day));
}
</script>

<input class="absolute inset-0 z-10 h-full w-full cursor-crosshair touch-pan-y opacity-0"
  type="range" aria-label={label} aria-valuetext={description}
  min="0" max={count - 1} bind:value={index} onpointerdown={inspect} onpointermove={inspect} />
