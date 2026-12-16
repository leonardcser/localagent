<script lang="ts">
import { type SmartKey, smartHints } from "#lib/domain/goals.ts";
import Tooltip from "#lib/ui/Tooltip.svelte";

let { covered }: { covered: Record<SmartKey, boolean> } = $props();
let keys = $derived(Object.keys(covered) as SmartKey[]);
let count = $derived(keys.filter((k) => covered[k]).length);
</script>

<!-- SMART as five letters that light up from what the goal says. -->
<div role="list" aria-label="SMART: {count} of 5" class="flex gap-0.5">
  {#each keys as k (k)}
    <Tooltip label={covered[k] ? smartHints[k].split(':')[0] : smartHints[k]}>
      {#snippet trigger({ props })}
        <span {...props} role="listitem" aria-label="{smartHints[k]}{covered[k] ? ', covered' : ''}"
          class="grid size-5 place-items-center rounded-xs text-[0.6875rem] font-bold transition-colors {covered[k] ? 'bg-goal text-bg' : 'bg-fill-strong text-fg-subtle'}">{k}</span>
      {/snippet}
    </Tooltip>
  {/each}
</div>
