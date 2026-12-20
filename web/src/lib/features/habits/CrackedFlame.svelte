<script lang="ts">
let { class: className }: { class?: string } = $props();
const uid = $props.id();
</script>

<!-- Lucide's flame, filled, with a crack through it. -->
<svg class={className} viewBox="2 1 20 23" fill="none" stroke-width="2.5" stroke-linejoin="round" aria-hidden="true">
  <mask id="crack-{uid}">
    <rect width="24" height="24" fill="white" />
    <path d="M15.5 4 9.5 12l5 3.5L10 25" stroke="black" stroke-linejoin="miter" />
  </mask>
  <path d="M12 3q1 4 4 6.5t3 5.5a1 1 0 0 1-14 0 5 5 0 0 1 1-3 1 1 0 0 0 5 0c0-2-1.5-3-1.5-5q0-2 2.5-4"
    fill="currentColor" stroke="currentColor" mask="url(#crack-{uid})" />
</svg>
