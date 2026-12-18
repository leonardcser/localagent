<script lang="ts">
let { frame }: { frame: ArrayBuffer | null } = $props();
let canvas: HTMLCanvasElement;
const samples: number[] = [];

$effect(() => {
  if (!canvas || !frame) return;
  const pcm = new Int16Array(frame);
  let sum = 0;
  for (const value of pcm) sum += value * value;
  const level = Math.min(1, Math.sqrt(sum / pcm.length) / 8192);
  const ctx = canvas.getContext("2d");
  if (!ctx) return;

  const dpr = window.devicePixelRatio || 1;
  const rect = canvas.getBoundingClientRect();
  canvas.width = rect.width * dpr;
  canvas.height = rect.height * dpr;
  ctx.scale(dpr, dpr);

  samples.push(level);
  samples.splice(0, Math.max(0, samples.length - Math.floor(rect.width / 4)));
  ctx.fillStyle = getComputedStyle(canvas).color;
  samples.forEach((vol, i) => {
    const x = rect.width - (samples.length - i) * 4;
    const h = Math.max(2, vol * rect.height * 0.85);
    ctx.beginPath();
    ctx.roundRect(x, (rect.height - h) / 2, 2, h, 1);
    ctx.fill();
  });
});
</script>

<canvas bind:this={canvas} class="h-full w-full text-fg-muted"></canvas>
