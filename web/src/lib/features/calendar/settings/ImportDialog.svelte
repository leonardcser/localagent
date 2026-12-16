<script lang="ts">
import { calendars } from "#lib/stores/calendars.svelte.ts";
import { entries } from "#lib/stores/entries.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Dialog from "#lib/ui/Dialog.svelte";
import Field from "#lib/ui/Field.svelte";
import Select from "#lib/ui/Select.svelte";
import { toasts } from "#lib/ui/toast.svelte.ts";

// Copies the events of an .ics file into a local calendar, to edit here.
let { open = $bindable(false) }: { open?: boolean } = $props();
const formId = $props.id();
const fileId = `${formId}-file`;

let target = $state(calendars.defaultId);
let file = $state<File>();
let busy = $state(false);

async function run() {
  if (!file) return;
  busy = true;
  const count = await calendars.import(target, await file.text());
  busy = false;
  if (count === null) return;
  void entries.refresh();
  toasts.show(`Imported ${count} ${count === 1 ? "event" : "events"}`);
  open = false;
}
</script>

<Dialog bind:open title="Import an .ics file">
  <form id={formId} class="flex flex-col gap-4" onsubmit={(e) => { e.preventDefault(); void run(); }}>
    <p class="text-fg-muted">The events are copied once into a calendar on this device, where you can edit them. To follow a calendar that changes, subscribe to it instead.</p>
    <Field label="File" id={fileId}>
      <input
        id={fileId}
        type="file"
        accept=".ics,text/calendar"
        required
        class="text-base text-fg-muted file:mr-3 file:h-ctl-md file:rounded-md file:border-0 file:bg-fill file:px-3 file:font-medium file:text-fg file:shadow-[inset_0_0_0_1px_var(--color-border)]"
        onchange={(e) => (file = e.currentTarget.files?.[0])}
      />
    </Field>
    {#if calendars.local.length > 1}
      <Field label="Into">
        <Select bind:value={target}>
          {#each calendars.local as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
        </Select>
      </Field>
    {/if}
  </form>
  {#snippet footer()}
    <Button variant="primary" type="submit" form={formId} disabled={busy || !file || !target}>{busy ? "Importing…" : "Import"}</Button>
  {/snippet}
</Dialog>
