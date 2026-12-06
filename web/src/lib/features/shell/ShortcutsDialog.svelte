<script lang="ts">
import Dialog from "#lib/ui/Dialog.svelte";
import Kbd from "#lib/ui/Kbd.svelte";
import { shortcutGroups, shortcuts } from "./shortcuts.svelte.ts";
</script>

<Dialog bind:open={shortcuts.helpOpen} title="Keyboard shortcuts">
  <div class="grid min-h-0 gap-x-8 gap-y-5 overflow-y-auto px-4 pt-3 pb-5 sm:grid-cols-2">
    {#each shortcutGroups() as group (group.title)}
      <section>
        <h3 class="mb-1.5 text-sm font-medium text-fg-subtle">{group.title}</h3>
        <dl class="flex flex-col">
          {#each group.items as [keys, label] (keys)}
            <div class="flex h-7 items-center justify-between gap-4">
              <dt class="text-base text-fg">{label}</dt>
              <dd><Kbd {keys} /></dd>
            </div>
          {/each}
        </dl>
      </section>
    {/each}
  </div>
</Dialog>
