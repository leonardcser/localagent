<script lang="ts">
import { formatShortcut } from "./keys.ts";

let { keys }: { keys: string } = $props();
</script>

<span class="inline-flex items-center gap-0.5">
  {#each formatShortcut(keys) as key}
    <kbd
      class="inline-flex h-4.5 min-w-4.5 items-center justify-center rounded-xs bg-fill px-1 font-sans text-xs text-fg-muted"
      >{key}</kbd
    >
  {/each}
</span>
