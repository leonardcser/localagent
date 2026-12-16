<script lang="ts">
import { calendars } from "#lib/stores/calendars.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Dialog from "#lib/ui/Dialog.svelte";
import Field from "#lib/ui/Field.svelte";
import Input from "#lib/ui/Input.svelte";
import HuePicker from "./HuePicker.svelte";
import { hostOf } from "./sync.ts";

// Subscribes to an .ics feed: a read-only copy refreshed from its URL.
let { open = $bindable(false) }: { open?: boolean } = $props();
const formId = $props.id();

let url = $state("");
let name = $state("");
let hue = $state<number>();
let busy = $state(false);
let valid = $derived(/^(https?|webcal):\/\/\S+$/i.test(url.trim()));

async function save() {
  busy = true;
  const feed = url.trim();
  const added = await calendars.add({
    name: name.trim() || hostOf(feed.replace(/^webcal:/i, "https:")),
    hue,
    url: feed,
  });
  busy = false;
  if (added) open = false;
}
</script>

<Dialog bind:open title="Subscribe to a calendar">
  <form id={formId} class="flex flex-col gap-4" onsubmit={(e) => { e.preventDefault(); if (valid) void save(); }}>
    <p class="text-fg-muted">Paste the link of a public calendar (.ics or webcal). Its events show here read-only and refresh on their own.</p>
    <Field label="Link">
      <Input bind:value={url} type="url" placeholder="webcal://…" required autofocus />
    </Field>
    <Field label="Name">
      <Input bind:value={name} placeholder="Holidays, Team…" maxlength={80} />
    </Field>
    <Field label="Color">
      <HuePicker bind:value={hue} />
    </Field>
  </form>
  {#snippet footer()}
    <Button variant="primary" type="submit" form={formId} disabled={busy || !valid}>Subscribe</Button>
  {/snippet}
</Dialog>
