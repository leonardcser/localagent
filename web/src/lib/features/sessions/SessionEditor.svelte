<script lang="ts">
import {
  atMinutes,
  formatMinutes,
  parseMinutes,
} from "#lib/domain/calendar.ts";
import { addDays, localDay } from "#lib/domain/dates.ts";
import { timer } from "#lib/domain/sessions.ts";
import { sessions } from "#lib/stores/sessions.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Dialog from "#lib/ui/Dialog.svelte";
import Field from "#lib/ui/Field.svelte";
import Input from "#lib/ui/Input.svelte";
import Textarea from "#lib/ui/Textarea.svelte";
import { sessionLabel } from "./label.ts";
import { sessionUi } from "./sessionUi.svelte.ts";

const formId = $props.id();
let draft = $derived(sessionUi.draft);
let session = $derived(draft?.kind === "edit" ? draft.session : null);
let owner = $derived(
  draft?.kind === "edit" ? draft.session : (draft?.owner ?? {}),
);
let owned = $derived(!!(owner.taskId || owner.habitId || owner.goalId));
let running = $derived(!!session && !session.endAt);

let title = $state("");
let note = $state("");
let day = $state("");
let from = $state("");
let to = $state("");
let error = $state("");

const minutesOf = (ms: number) => {
  const d = new Date(ms);
  return d.getHours() * 60 + d.getMinutes();
};

// Load the fields each time the editor opens.
$effect.pre(() => {
  const d = sessionUi.draft;
  if (!d) return;
  const s = d.kind === "edit" ? d.session : null;
  const start = s ? s.startAt : d.kind === "log" ? d.startAt : Date.now();
  const end = s ? s.endAt : d.kind === "log" ? d.endAt : undefined;
  title = s?.title ?? (d.kind === "log" ? (d.owner.title ?? "") : "");
  note = s?.note ?? "";
  day = localDay(new Date(start));
  from = formatMinutes(minutesOf(start));
  to = end ? formatMinutes(minutesOf(end)) : "";
  error = "";
});

/** The span in the fields; an end before the start is the next day. */
function span(): { startAt: number; endAt?: number } | null {
  const a = parseMinutes(from);
  if (a === null || !day) return null;
  const startAt = atMinutes(day, a);
  if (running) return { startAt };
  const b = parseMinutes(to);
  if (b === null) return null;
  const endAt = atMinutes(b > a ? day : addDays(day, 1), b);
  return { startAt, endAt };
}

function save(e?: Event) {
  e?.preventDefault();
  const d = sessionUi.draft;
  const s = span();
  if (!d || !s) {
    error = "Enter a start and an end time.";
    return;
  }
  const now = Date.now();
  if (s.startAt > now || (s.endAt && s.endAt > now)) {
    error = "Sessions can't be in the future.";
    return;
  }
  const text = {
    title: owned ? undefined : title.trim() || null,
    note: note.trim() || null,
  };
  if (d.kind === "edit") void sessions.update(d.session.id, { ...s, ...text });
  else if (s.endAt)
    sessions.add({ ...d.owner, ...text, startAt: s.startAt, endAt: s.endAt });
  sessionUi.close();
}

function remove() {
  if (!session) return;
  sessions.remove(session.id);
  sessionUi.close();
}

function onkeydown(e: KeyboardEvent) {
  if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) save(e);
}
</script>

<Dialog
  bind:open={() => draft !== null, (v) => { if (!v) sessionUi.close(); }}
  title={session ? "Edit session" : "Log time"}
  subtitle={owned ? sessionLabel(owner) : undefined}
  size="sm"
>
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions: ⌘↵ saves from any field -->
  <form id={formId} class="flex flex-col gap-4" onsubmit={save} {onkeydown}>
    {#if !owned}
      <Field label="What">
        <Input bind:value={title} placeholder="Focus session" autocomplete="off" />
      </Field>
    {/if}
    <Field label="Date">
      <Input type="date" bind:value={day} max={localDay()} required oninput={() => (error = "")} />
    </Field>
    <div class="grid grid-cols-2 gap-3">
      <Field label="Start">
        <Input type="time" bind:value={from} required oninput={() => (error = "")} />
      </Field>
      {#if running && session}
        <div class="flex flex-col gap-1.5">
          <span class="text-sm font-medium text-fg-muted">Running</span>
          <span class="flex h-ctl-md items-center tabular-nums text-focus">{timer(sessions.now - session.startAt)}</span>
        </div>
      {:else}
        <Field label="End">
          <Input type="time" bind:value={to} required oninput={() => (error = "")} />
        </Field>
      {/if}
    </div>
    {#if error}<p class="-mt-2 text-sm text-danger" role="alert">{error}</p>{/if}
    <Field label="Note">
      <Textarea bind:value={note} maxHeight={160} placeholder="What got done" class="control-well min-h-ctl-md px-2.5 py-1.5" />
    </Field>
  </form>
  {#snippet footer()}
    {#if session}<Button variant="danger" class="mr-auto" onclick={remove}>Delete</Button>{/if}
    {#if running}<Button onclick={() => { void sessions.stop(); sessionUi.close(); }}>Stop</Button>{/if}
    <Button variant="primary" type="submit" form={formId}>Save</Button>
  {/snippet}
</Dialog>
