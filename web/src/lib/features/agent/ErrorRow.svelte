<script lang="ts">
import CircleAlert from "@lucide/svelte/icons/circle-alert";

let { content }: { content: string } = $props();
let detail = $derived(content.replace(/^Error processing message:\s*/i, ""));
</script>

<details class="group text-sm text-fg-subtle">
  <summary class="flex h-6 cursor-default list-none items-center gap-1.5 hover:text-fg-muted">
    <CircleAlert class="size-3.5 text-danger" strokeWidth={2} />
    The agent couldn't answer
  </summary>
  <pre class="mt-1 max-h-40 overflow-auto rounded-sm bg-fill p-2 font-mono text-xs whitespace-pre-wrap break-all">{detail}</pre>
</details>
