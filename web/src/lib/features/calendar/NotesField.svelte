<script lang="ts">
import Textarea from "#lib/ui/Textarea.svelte";

let { value = $bindable(""), onblur }: { value?: string; onblur?: () => void } =
  $props();
</script>

<Textarea
  bind:value
  placeholder="Add notes…"
  aria-label="Notes"
  maxHeight={240}
  class="control-well min-h-ctl-md px-2.5 py-1.5"
  {onblur}
/>
