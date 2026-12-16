<script lang="ts">
import { lookColor, lookIcon, type Look } from "./icons.ts";
let { look }: { look: Look } = $props();
let Icon = $derived(lookIcon(look.icon));
</script>

<span aria-hidden="true" class="grid size-10 shrink-0 place-items-center rounded-full bg-current/12" style:color={lookColor(look)}>
  <Icon class="size-5" strokeWidth={1.85} />
</span>
