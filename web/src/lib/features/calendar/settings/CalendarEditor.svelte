<script lang="ts">
import { untrack } from "svelte";
import type { Calendar } from "#lib/api/types.ts";
import { calendars } from "#lib/stores/calendars.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Dialog from "#lib/ui/Dialog.svelte";
import Field from "#lib/ui/Field.svelte";
import Input from "#lib/ui/Input.svelte";
import HuePicker from "./HuePicker.svelte";

// Names and colors a calendar, or adds a local one.
let {
  open = $bindable(false),
  calendar,
}: { open?: boolean; calendar?: Calendar } = $props();
const formId = $props.id();

const initial = untrack(() => calendar);
let name = $state(initial?.name ?? "");
let hue = $state(initial?.hue);
let busy = $state(false);
let valid = $derived(!!name.trim());

async function save() {
  busy = true;
  const done = calendar
    ? await calendars.update(calendar.id, {
        name: name.trim(),
        hue: hue ?? null,
      })
    : !!(await calendars.add({ name: name.trim(), hue }));
  busy = false;
  if (done) open = false;
}
</script>

<Dialog bind:open title={calendar ? "Edit calendar" : "New calendar"} size="sm">
  <form id={formId} class="flex flex-col gap-4" onsubmit={(e) => { e.preventDefault(); if (valid) void save(); }}>
    <Field label="Name">
      <Input bind:value={name} placeholder="Personal, Work…" maxlength={80} required autofocus />
    </Field>
    <Field label="Color">
      <HuePicker bind:value={hue} />
    </Field>
  </form>
  {#snippet footer()}
    <Button variant="primary" type="submit" form={formId} disabled={busy || !valid}>{calendar ? "Save" : "Add calendar"}</Button>
  {/snippet}
</Dialog>
