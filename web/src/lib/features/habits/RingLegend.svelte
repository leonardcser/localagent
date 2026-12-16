<script lang="ts">
import HabitRing from "./HabitRing.svelte";
</script>

<!-- Keys the completion ring: open, partial, done, and a dot for a day off. -->
<span class="flex items-center gap-3 text-xs text-fg-subtle" aria-hidden="true">
  <span class="flex items-center gap-1"><HabitRing value={0} class="size-3" />Open</span>
  <span class="flex items-center gap-1"><HabitRing value={0.5} class="size-3" />Partial</span>
  <span class="flex items-center gap-1"><HabitRing value={1} class="size-3" />Done</span>
  <span class="flex items-center gap-1"><span class="size-1 rounded-full bg-fill-strong"></span>Off</span>
</span>
