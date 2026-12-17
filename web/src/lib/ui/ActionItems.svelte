<script lang="ts">
import MenuCheckItem from "./MenuCheckItem.svelte";
import MenuItem from "./MenuItem.svelte";
import MenuSeparator from "./MenuSeparator.svelte";
import MenuSub from "./MenuSub.svelte";
import type { RowAction } from "./types.ts";

let { actions }: { actions: RowAction[] } = $props();
let safe = $derived(actions.filter((a) => !a.danger));
let danger = $derived(actions.filter((a) => a.danger));
</script>

{#snippet item(a: RowAction)}
  <MenuItem label={a.label} icon={a.icon} shortcut={a.shortcut} danger={a.danger} disabled={a.disabled} onSelect={() => a.run?.()} />
{/snippet}

<!-- Actions as the items of a dropdown or context menu. -->
{#each safe as a (a.label)}
  {#if a.choices}
    <MenuSub label={a.label} icon={a.icon} hint={a.hint} class="max-h-80 overflow-y-auto">
      {#each a.choices as c (c.id)}<MenuCheckItem label={c.label} checked={c.checked} onSelect={c.run} />{/each}
    </MenuSub>
  {:else}
    {@render item(a)}
  {/if}
{/each}
{#if safe.length && danger.length}<MenuSeparator />{/if}
{#each danger as a (a.label)}{@render item(a)}{/each}
