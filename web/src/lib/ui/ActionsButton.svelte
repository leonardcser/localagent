<script lang="ts">
import ArrowLeft from "@lucide/svelte/icons/arrow-left";
import Ellipsis from "@lucide/svelte/icons/ellipsis";
import type { Snippet } from "svelte";
import ActionItems from "./ActionItems.svelte";
import { cn } from "./cn.ts";
import Dialog from "./Dialog.svelte";
import IconButton from "./IconButton.svelte";
import Menu from "./Menu.svelte";
import { mouse } from "./mouse.ts";
import OptionItem from "./OptionItem.svelte";
import type { ControlSize, RowAction } from "./types.ts";

let {
  name,
  subtitle,
  leading,
  panel,
  actions,
  open = $bindable(false),
  size = "md",
  class: className,
}: {
  /** What the actions are for: the sheet's title and the button's label. */
  name: string;
  subtitle?: string;
  /** The sheet's badge. */
  leading?: Snippet;
  /** Shown above the actions in the sheet. */
  panel?: Snippet;
  /** Danger actions go last, after a separator. */
  actions: RowAction[];
  open?: boolean;
  /** The button's size with a mouse; on touch screens it is always large. */
  size?: ControlSize;
  class?: string;
} = $props();

/** The action whose choices the sheet shows. */
let choosing = $state<string | null>(null);
let chosen = $derived(actions.find((a) => a.choices && a.label === choosing));

function show() {
  choosing = null;
  open = true;
}

function pick(run?: () => void) {
  open = false;
  run?.();
}
</script>

{#snippet back()}
  <IconButton icon={ArrowLeft} label="Back" class="-ml-1.5" onclick={() => (choosing = null)} />
{/snippet}

<!-- The three dots of a row or a page: a dropdown with a mouse, a sheet on touch screens. -->
{#if mouse.current}
  <Menu bind:open>
    {#snippet trigger({ props })}
      <IconButton {...props} {size} label="Options for {name}" icon={Ellipsis} tooltip={false} class={className} />
    {/snippet}
    <ActionItems {actions} />
  </Menu>
{:else}
  <button type="button" aria-label="Options for {name}" aria-haspopup="dialog" onclick={show}
    class={cn("group/dots -my-1.5 grid size-11 shrink-0 place-items-center text-fg-muted", className)}>
    <Ellipsis class="size-9 rounded-full p-1.5 transition-colors group-active/dots:bg-fill" strokeWidth={2.5} />
  </button>
  {#if open}
    <Dialog bind:open title={chosen?.label ?? name} subtitle={chosen ? undefined : subtitle} leading={chosen ? back : leading} size="sm">
      {#if chosen}
        <div class="-mx-2 -mt-2">
          {#each chosen.choices as c (c.id)}
            <OptionItem label={c.label} checked={c.checked} onclick={() => pick(c.run)} />
          {/each}
        </div>
      {:else}
        {#if panel}<div class="pb-4">{@render panel()}</div>{/if}
        <div class={panel ? "-mx-4 border-t border-border px-2 pt-2" : "-mx-2 -mt-2"}>
          {#each actions.filter((a) => !a.menuOnly) as a (a.label)}
            <OptionItem label={a.label} icon={a.icon} hint={a.hint} more={!!a.choices} danger={a.danger} disabled={a.disabled}
              onclick={() => (a.choices ? (choosing = a.label) : pick(a.run))} />
          {/each}
        </div>
      {/if}
    </Dialog>
  {/if}
{/if}
