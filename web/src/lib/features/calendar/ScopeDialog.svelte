<script lang="ts">
import Button from "#lib/ui/Button.svelte";
import Dialog from "#lib/ui/Dialog.svelte";
import { calendar } from "./calendar.svelte.ts";

// Asks whether a change to a repeating entry applies to one occurrence or all.
let asking = $derived(calendar.asking);
</script>

<Dialog
  bind:open={() => !!asking, (open) => { if (!open) asking?.answer(null); }}
  title="{asking?.verb ?? 'Change'} a repeating event"
  size="sm"
  dismissible={false}
>
  <p class="text-fg-muted">Apply this to this event only, or to every event in the series?</p>
  {#snippet footer()}
    <Button variant="ghost" class="mr-auto touch:mr-0" onclick={() => asking?.answer(null)}>Cancel</Button>
    <Button onclick={() => asking?.answer("all")}>All events</Button>
    <Button variant="primary" onclick={() => asking?.answer("this")}>This event</Button>
  {/snippet}
</Dialog>
