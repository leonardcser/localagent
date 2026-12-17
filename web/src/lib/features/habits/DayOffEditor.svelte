<script lang="ts">
import type { DayOff } from "#lib/api/types.ts";
import { addDays } from "#lib/domain/dates.ts";
import { habits } from "#lib/stores/habits.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Dialog from "#lib/ui/Dialog.svelte";
import Field from "#lib/ui/Field.svelte";
import Input from "#lib/ui/Input.svelte";
import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
import Select from "#lib/ui/Select.svelte";

/**
 * Takes days off, or edits a day off: for one habit or all, from a day until
 * a last day or until resumed. Nothing counts on those days and no streak breaks.
 */
let {
  open = $bindable(),
  habitId,
  start = clock.today,
  dayOff,
}: {
  open: boolean;
  /** Preset for one habit; none means every habit. */
  habitId?: string;
  /** The first day off to suggest. */
  start?: string;
  /** The day off being edited. */
  dayOff?: DayOff;
} = $props();
const formId = $props.id();

type Length = "day" | "until" | "open";
// svelte-ignore state_referenced_locally
let who = $state(dayOff ? (dayOff.habitId ?? "") : (habitId ?? ""));
// svelte-ignore state_referenced_locally
let from = $state(dayOff?.startOn ?? start);
// svelte-ignore state_referenced_locally
let length = $state<Length>(
  !dayOff
    ? "day"
    : !dayOff.endOn
      ? "open"
      : dayOff.endOn === addDays(dayOff.startOn, 1)
        ? "day"
        : "until",
);
/** The last day off, inclusive, when choosing a range. */
// svelte-ignore state_referenced_locally
let through = $state(
  dayOff?.endOn ? addDays(dayOff.endOn, -1) : addDays(start, 2),
);
// svelte-ignore state_referenced_locally
let note = $state(dayOff?.note ?? "");
let busy = $state(false);

const lengths: { value: Length; label: string }[] = [
  { value: "day", label: "This day" },
  { value: "until", label: "Until a date" },
  { value: "open", label: "Until resumed" },
];
let choices = $derived(habits.all.filter((h) => !h.endOn));
let endOn = $derived(
  length === "open" ? null : addDays(length === "day" ? from : through, 1),
);
let valid = $derived(
  !!from && (length !== "until" || (!!through && through >= from)),
);

async function save() {
  busy = true;
  const fields = { startOn: from, endOn, note: note.trim() || null };
  const saved = dayOff
    ? await habits.updateDayOff(dayOff.id, fields)
    : await habits.addDayOff({ ...fields, habitId: who || undefined });
  busy = false;
  if (saved) open = false;
}

async function remove() {
  if (!dayOff) return;
  busy = true;
  if (await habits.removeDayOff(dayOff.id)) open = false;
  busy = false;
}
</script>

<Dialog bind:open title={dayOff ? 'Edit day off' : 'Take days off'}>
  <form id={formId} class="flex flex-col gap-4" onsubmit={(e) => { e.preventDefault(); if (valid) void save(); }}>
    <p class="text-fg-muted">Days off don't count toward your score or break a streak. To let a habit go for one day and count it as missed, use Skip.</p>
    <Field label="For">
      <Select bind:value={who} disabled={!!dayOff}>
        <option value="">All habits</option>
        {#each choices as h (h.id)}<option value={h.id}>{h.title}</option>{/each}
      </Select>
    </Field>
    <Field label="From">
      <Input type="date" bind:value={from} required />
    </Field>
    <Field label="How long">
      <SegmentedControl label="How long" bind:value={length} options={lengths} />
    </Field>
    {#if length === 'until'}
      <Field label="Last day off">
        <Input type="date" min={from} bind:value={through} required />
      </Field>
    {/if}
    <Field label="Note">
      <Input bind:value={note} placeholder="Hackathon, travel, sick…" maxlength={80} />
    </Field>
  </form>
  {#snippet footer()}
    {#if dayOff}<Button variant="danger" class="mr-auto" disabled={busy} onclick={remove}>Delete</Button>{/if}
    <Button variant="primary" type="submit" form={formId} disabled={busy || !valid}>{dayOff ? 'Save' : 'Take days off'}</Button>
  {/snippet}
</Dialog>
