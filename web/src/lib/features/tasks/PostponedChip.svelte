<script lang="ts">
import RedoDot from "@lucide/svelte/icons/redo-dot";
import { SLIP_LIMIT } from "#lib/domain/priority.ts";
import SlipChip from "#lib/ui/SlipChip.svelte";

let { count }: { count: number } = $props();
</script>

<SlipChip urgent={count >= SLIP_LIMIT}><RedoDot class="size-3" strokeWidth={2.25} aria-hidden="true" />Postponed {count}×</SlipChip>
