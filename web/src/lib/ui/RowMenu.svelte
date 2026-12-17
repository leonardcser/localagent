<script lang="ts">
import Ellipsis from "@lucide/svelte/icons/ellipsis";
import type { Snippet } from "svelte";
import { MediaQuery } from "svelte/reactivity";
import ContextMenu from "./ContextMenu.svelte";
import Dialog from "./Dialog.svelte";
import IconButton from "./IconButton.svelte";
import Menu from "./Menu.svelte";
import MenuItem from "./MenuItem.svelte";
import MenuSeparator from "./MenuSeparator.svelte";
import OptionItem from "./OptionItem.svelte";
import type { RowAction } from "./types.ts";

let {
  name,
  subtitle,
  leading,
  panel,
  actions,
  children,
}: {
  /** What the row is: the sheet's title and the options button's label. */
  name: string;
  subtitle?: string;
  /** The sheet's badge. */
  leading?: Snippet;
  /** Shown above the actions in the sheet. */
  panel?: Snippet;
  /** Danger actions go last, after a separator. */
  actions: RowAction[];
  children: Snippet;
} = $props();
const wide = new MediaQuery("(min-width: 900px) and (pointer: fine)");
let open = $state(false);
let safe = $derived(actions.filter((a) => !a.danger));
let danger = $derived(actions.filter((a) => a.danger));
let sheet = $derived(actions.filter((a) => !a.menuOnly));
</script>

{#snippet menu()}
  {#each safe as a (a.label)}<MenuItem label={a.label} icon={a.icon} onSelect={a.run} />{/each}
  {#if danger.length}
    <MenuSeparator />
    {#each danger as a (a.label)}<MenuItem label={a.label} icon={a.icon} danger onSelect={a.run} />{/each}
  {/if}
{/snippet}

<!-- A row's actions: right click or a hover button on desktop, a sheet on touch screens. -->
{#if wide.current}
  <div class="relative grid min-w-0">
    <ContextMenu {menu}>{@render children()}</ContextMenu>
    <!-- Floats beside the ring on hover, so it takes no room and rings line up. -->
    <div class="absolute top-1/2 right-12 -translate-y-1/2 rounded-md bg-hover opacity-0 transition-opacity group-hover/row:opacity-100 focus-within:opacity-100 has-data-[state=open]:opacity-100">
      <Menu>
        {#snippet trigger({ props })}
          <IconButton {...props} label="Options for {name}" icon={Ellipsis} tooltip={false} />
        {/snippet}
        {@render menu()}
      </Menu>
    </div>
  </div>
{:else}
  <div class="grid min-w-0 grid-cols-[minmax(0,1fr)_auto] items-center">
    {@render children()}
    <button type="button" aria-label="Options for {name}" aria-haspopup="dialog" onclick={() => (open = true)}
      class="group ml-1 grid size-11 shrink-0 place-items-center text-fg-muted">
      <Ellipsis class="size-9 rounded-full p-1.5 transition-colors group-active:bg-fill" strokeWidth={2.5} />
    </button>
  </div>
  {#if open}
    <Dialog bind:open title={name} {subtitle} {leading} size="sm">
      {#if panel}<div class="pb-4">{@render panel()}</div>{/if}
      <div class={panel ? '-mx-4 border-t border-border px-2 pt-2' : '-mx-2 -mt-2'}>
        {#each sheet as a (a.label)}
          <OptionItem label={a.label} icon={a.icon} danger={a.danger} onclick={() => { open = false; a.run(); }} />
        {/each}
      </div>
    </Dialog>
  {/if}
{/if}
