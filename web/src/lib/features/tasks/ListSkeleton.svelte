<script lang="ts">
import Skeleton from "#lib/ui/Skeleton.svelte";
</script>

<!-- Same geometry as task rows, so the list does not jump when data arrives. -->
<div class="flex flex-col px-gutter pt-1" aria-hidden="true">
  {#each [62, 48, 70, 40, 55] as w, i (i)}
    <div class="flex h-row items-center gap-3">
      <Skeleton class="size-4.5 rounded-full touch:size-5.5" />
      <Skeleton class="h-3" style="width:{w}%" />
    </div>
  {/each}
</div>
