<script lang="ts">
import X from "@lucide/svelte/icons/x";
import { tick } from "svelte";
import {
  atMinutes,
  formatMinutes,
  parseMinutes,
} from "#lib/domain/calendar.ts";
import { addDays, duration, localDay } from "#lib/domain/dates.ts";
import {
  isOwned,
  ownerOf,
  type SessionOwner,
  timer,
} from "#lib/domain/sessions.ts";
import TaskPicker from "#lib/features/calendar/TaskPicker.svelte";
import { sessions } from "#lib/stores/sessions.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Dialog from "#lib/ui/Dialog.svelte";
import Field from "#lib/ui/Field.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import Input from "#lib/ui/Input.svelte";
import Textarea from "#lib/ui/Textarea.svelte";
import { sessionLabel } from "./label.ts";
import { sessionUi } from "./sessionUi.svelte.ts";

const formId = $props.id();
let draft = $derived(sessionUi.draft);
let session = $derived(draft?.kind === "edit" ? draft.session : null);
/** The task, habit, goal or project it is for; none for a titled session. */
let owner = $state<SessionOwner>({});
let owned = $derived(isOwned(owner));
let running = $derived(!!session && !session.endAt);

let title = $state("");
let note = $state("");
let day = $state("");
let from = $state("");
let to = $state("");
let error = $state("");
let dayField = $state<HTMLInputElement>();
/** The fields as opened: untouched times keep their seconds. */
let loaded = { day: "", from: "", to: "", startAt: 0, endAt: 0 };

const minutesOf = (ms: number) => {
  const d = new Date(ms);
  return d.getHours() * 60 + d.getMinutes();
};

// Load the fields each time the editor opens.
$effect.pre(() => {
  const d = sessionUi.draft;
  if (!d) return;
  const s = d.kind === "edit" ? d.session : null;
  const was = s ?? (d.kind === "log" ? d.owner : {});
  owner = isOwned(was) ? ownerOf(was) : {};
  const start = s ? s.startAt : d.kind === "log" ? d.startAt : Date.now();
  const end = s ? s.endAt : d.kind === "log" ? d.endAt : undefined;
  title = s?.title ?? (d.kind === "log" ? (d.owner.title ?? "") : "");
  note = s?.note ?? "";
  day = localDay(new Date(start));
  from = formatMinutes(minutesOf(start));
  to = end ? formatMinutes(minutesOf(end)) : "";
  error = "";
  loaded = { day, from, to, startAt: start, endAt: end ?? 0 };
});

/** The span in the fields; an end before the start is the next day. */
function span(): { startAt: number; endAt?: number } | null {
  const a = parseMinutes(from);
  if (a === null || !day) return null;
  const kept = day === loaded.day && from === loaded.from;
  const startAt = kept ? loaded.startAt : atMinutes(day, a);
  if (running) return { startAt };
  const b = parseMinutes(to);
  if (b === null) return null;
  const endAt =
    kept && to === loaded.to && loaded.endAt
      ? loaded.endAt
      : atMinutes(b > a ? day : addDays(day, 1), b);
  return { startAt, endAt };
}

/** How long the entered span lasts, shown under the end time. */
let length = $derived.by(() => {
  const s = span();
  return s?.endAt ? duration(s.endAt - s.startAt) : undefined;
});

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
  const fields = {
    taskId: owner.taskId ?? null,
    habitId: owner.habitId ?? null,
    goalId: owner.goalId ?? null,
    projectId: owner.projectId ?? null,
    title: owned ? null : title.trim() || null,
    note: note.trim() || null,
  };
  if (d.kind === "edit")
    void sessions.update(d.session.id, { ...s, ...fields });
  else if (s.endAt)
    sessions.add({ ...fields, startAt: s.startAt, endAt: s.endAt });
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
  size="sm"
>
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions: ⌘↵ saves from any field -->
  <form id={formId} class="flex flex-col gap-4" onsubmit={save} {onkeydown}>
    <Field label="What">
      {#if owned}
        <div class="control-well flex h-ctl-md items-center gap-2 pr-1 pl-2.5">
          <span class="min-w-0 flex-1 truncate">{sessionLabel(owner)}</span>
          <IconButton icon={X} size="sm" label="Pick something else" onclick={() => { owner = {}; title = ""; }} />
        </div>
      {:else}
        <TaskPicker bind:query={title} browse={false} placeholder="A task, habit, project or anything" onpick={async (o) => { owner = o; await tick(); dayField?.focus(); }} />
      {/if}
    </Field>
    <Field label="Date">
      <Input type="date" bind:value={day} bind:ref={dayField} max={localDay()} required oninput={() => (error = "")} />
    </Field>
    <div class="grid grid-cols-2 gap-3">
      <Field label="Start">
        <Input type="time" bind:value={from} required oninput={() => (error = "")} />
      </Field>
      {#if running && session}
        <div class="flex flex-col gap-1.5">
          <span class="text-sm font-medium text-fg-muted">This session</span>
          <span class="flex h-ctl-md items-center tabular-nums text-focus">{timer(sessions.now - session.startAt)}</span>
        </div>
      {:else}
        <Field label="End" hint={length}>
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
