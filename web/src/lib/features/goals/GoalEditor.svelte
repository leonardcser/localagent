<script lang="ts">
import ChevronLeft from "@lucide/svelte/icons/chevron-left";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import Sparkles from "@lucide/svelte/icons/sparkles";
import { untrack } from "svelte";
import type { Goal, GoalPatch, Horizon, Measure } from "#lib/api/types.ts";
import { addDays } from "#lib/domain/dates.ts";
import {
  avoidance,
  goalHabits,
  goalTasks,
  horizonLabels,
  horizons,
  period,
  periodLabel,
  shiftPeriod,
  smart,
} from "#lib/domain/goals.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { goals } from "#lib/stores/goals.svelte.ts";
import { habits } from "#lib/stores/habits.svelte.ts";
import { tags } from "#lib/stores/tags.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Dialog from "#lib/ui/Dialog.svelte";
import Field from "#lib/ui/Field.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import Input from "#lib/ui/Input.svelte";
import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
import Select from "#lib/ui/Select.svelte";
import Textarea from "#lib/ui/Textarea.svelte";
import LookPicker from "#lib/features/icons/LookPicker.svelte";
import { sharpen } from "./agent.ts";
import GoalPicker from "./GoalPicker.svelte";
import type { GoalDefaults } from "./goalUi.svelte.ts";
import SmartChips from "./SmartChips.svelte";

let {
  goal,
  defaults = {},
  open = $bindable(),
}: { goal?: Goal; defaults?: GoalDefaults; open: boolean } = $props();
const formId = $props.id();
const initial = untrack(() => goal);
const start = untrack(() => defaults);

let title = $state(initial?.title ?? "");
let horizon = $state<Horizon>(initial?.horizon ?? start.horizon ?? "week");
// A day inside the chosen period; custom goals use their own dates.
let anchor = $state(initial?.startOn ?? start.startOn ?? clock.today);
let customStart = $state(initial?.startOn ?? clock.today);
let customLast = $state(
  initial?.horizon === "custom"
    ? addDays(initial.endOn, -1)
    : addDays(clock.today, 29),
);
let measure = $state<Measure>(initial?.measure ?? "done");
let target = $state(String(initial?.target ?? ""));
let unit = $state(initial?.unit ?? "");
let stretch = $state(initial?.stretch ?? false);
let doneWhen = $state(initial?.doneWhen ?? "");
let why = $state(initial?.why ?? "");
let parentId = $state(initial?.parentId ?? start.parentId ?? "");
let tagId = $state(initial?.tagId ?? "");
// A new sub-goal looks like its parent until another look is picked.
const parentLook = untrack(() =>
  start.parentId ? goals.byId.get(start.parentId) : undefined,
);
let icon = $state(initial?.icon ?? parentLook?.icon ?? "target");
let hue = $state(initial ? initial.hue : parentLook?.hue);
let obstacle = $state(initial?.obstacle ?? "");
let plan = $state(initial?.plan ?? "");
let woop = $state(!!(initial?.obstacle || initial?.plan));

let span = $derived(
  horizon === "custom"
    ? { startOn: customStart, endOn: addDays(customLast, 1) }
    : period(horizon, anchor),
);
function shift(n: number) {
  if (horizon !== "custom")
    anchor = shiftPeriod(horizon, span.startOn, n).startOn;
}
let amount = $derived(Number.parseFloat(target));
let invalid = $derived(
  !title.trim() ||
    (measure === "number" && !(amount > 0)) ||
    span.endOn <= span.startOn,
);

let patch = $derived<
  GoalPatch & { title: string; startOn: string; endOn: string }
>({
  title: title.trim(),
  icon,
  hue: hue ?? null,
  horizon,
  startOn: span.startOn,
  endOn: span.endOn,
  measure,
  target: measure === "number" && amount > 0 ? amount : null,
  unit: measure === "number" ? unit.trim() || null : null,
  stretch,
  doneWhen: doneWhen.trim() || null,
  why: why.trim() || null,
  parentId: parentId || null,
  tagId: tagId || null,
  obstacle: obstacle.trim() || null,
  plan: plan.trim() || null,
});

// SMART from what the form says so far.
let supporting = $derived(
  initial
    ? goalTasks(initial, tasks.all).length +
        goalHabits(initial, habits.all).length
    : 0,
);
let covered = $derived(
  smart(
    {
      measure,
      doneWhen: patch.doneWhen ?? undefined,
      why: patch.why ?? undefined,
      parentId: patch.parentId ?? undefined,
      plan: patch.plan ?? undefined,
    },
    supporting,
  ),
);

// Goals sharing the period: three is plenty.
let siblings = $derived(
  goals.active.filter(
    (g) =>
      g.id !== initial?.id &&
      g.horizon === horizon &&
      horizon !== "custom" &&
      g.startOn === span.startOn,
  ).length,
);
// Bigger goals: longer horizons, never this goal.
let parents = $derived(
  goals.active.filter(
    (g) =>
      g.id !== initial?.id &&
      g.horizon !== "custom" &&
      (horizon === "custom" ||
        horizons.indexOf(g.horizon) < horizons.indexOf(horizon)),
  ),
);
let areas = $derived(
  tags.all
    .map((t) => ({ id: t.id, path: tags.path(t.id) }))
    .sort((a, b) => a.path.localeCompare(b.path)),
);

function save(e?: Event) {
  e?.preventDefault();
  if (invalid) return;
  if (initial) void goals.update(initial.id, patch);
  else goals.add(patch);
  open = false;
}

function remove() {
  if (!initial) return;
  goals.remove(initial.id);
  open = false;
}

function onkeydown(e: KeyboardEvent) {
  if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) save(e);
}
</script>

<Dialog bind:open title={initial ? 'Edit goal' : 'New goal'} size="md">
  {#snippet trailing()}<SmartChips {covered} />{/snippet}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions: ⌘↵ saves from any field -->
  <form id={formId} class="flex flex-col gap-5" onsubmit={save} {onkeydown}>
    <Field label="Goal" hint={avoidance(title) ? 'Goals about what to do work better than what to stop: try "Walk after dinner" over "Stop snacking".' : undefined}>
      <Input bind:value={title} placeholder="Run a half marathon" required maxlength={200} autofocus />
    </Field>
    <LookPicker bind:icon bind:hue />

    <div class="flex flex-col gap-3">
      <Field label="Horizon">
        <SegmentedControl label="Horizon" bind:value={horizon} options={horizons.map((h) => ({ value: h, label: horizonLabels[h] }))} />
      </Field>
      {#if horizon === 'custom'}
        <div class="grid grid-cols-2 gap-3">
          <Field label="From"><Input type="date" bind:value={customStart} required /></Field>
          <Field label="Until" error={span.endOn <= span.startOn ? 'Ends before it starts.' : undefined}><Input type="date" bind:value={customLast} min={customStart} required /></Field>
        </div>
      {:else}
        <div class="flex items-center gap-1" role="group" aria-label="Period">
          <IconButton icon={ChevronLeft} label="Previous {horizon}" onclick={() => shift(-1)} />
          <span class="min-w-0 flex-1 text-center font-medium tabular-nums">{periodLabel(horizon, span.startOn, span.endOn, clock.today)}</span>
          <IconButton icon={ChevronRight} label="Next {horizon}" onclick={() => shift(1)} />
        </div>
      {/if}
      {#if siblings >= 3}
        <p class="text-sm text-fg-muted">You already have {siblings} goals for this {horizon}. Three is plenty: fewer goals get more done.</p>
      {/if}
    </div>

    <div class="flex flex-col gap-3">
      <Field label="Measure">
        <SegmentedControl label="Measure" bind:value={measure} options={[{ value: 'done', label: 'Done or not' }, { value: 'number', label: 'A number' }, { value: 'tasks', label: 'Its tasks' }]} />
      </Field>
      {#if measure === 'number'}
        <div class="grid grid-cols-2 gap-3">
          <Field label="Target"><Input type="number" inputmode="decimal" min="0" step="any" bind:value={target} placeholder="21" required /></Field>
          <Field label="Unit"><Input bind:value={unit} placeholder="km" maxlength={20} /></Field>
        </div>
      {:else if measure === 'tasks'}
        <p class="text-sm text-fg-muted">Progress follows the tasks you link to this goal.</p>
      {/if}
      <Field label="Ambition" hint={stretch ? 'A stretch goal is won at 70%: aim high without setting up a loss.' : 'A commitment: all of it counts as won.'}>
        <SegmentedControl label="Ambition" bind:value={() => (stretch ? 'stretch' : 'commit'), (v) => (stretch = v === 'stretch')} options={[{ value: 'commit', label: 'Commit' }, { value: 'stretch', label: 'Stretch' }]} />
      </Field>
    </div>

    <Field label="Done when">
      <Input bind:value={doneWhen} placeholder="I cross the finish line of a 21 km race" maxlength={300} />
    </Field>
    <Field label="Why it matters">
      <Textarea bind:value={why} maxHeight={120} placeholder="What it changes for you" class="control-well min-h-ctl-md px-2.5 py-1.5" />
    </Field>

    <div class="grid gap-3 sm:grid-cols-2">
      {#if parents.length || parentId}
        <Field label="Part of">
          <GoalPicker bind:value={parentId} goals={parents} none="No bigger goal" />
        </Field>
      {/if}
      {#if areas.length}
        <Field label="Area">
          <Select bind:value={tagId}>
            <option value="">No area</option>
            {#each areas as a (a.id)}<option value={a.id}>{a.path}</option>{/each}
          </Select>
        </Field>
      {/if}
    </div>

    <div class="flex flex-col gap-3 rounded-lg bg-fill/60 p-3">
      <button type="button" aria-expanded={woop} class="flex items-center gap-1.5 text-left text-sm font-medium" onclick={() => (woop = !woop)}>
        <ChevronRight class="size-4 transition-transform duration-150 {woop ? 'rotate-90' : ''}" />
        Plan for obstacles
        <span class="font-normal text-fg-muted">· if-then plans help you follow through</span>
      </button>
      {#if woop}
        <Field label="What could get in the way">
          <Input bind:value={obstacle} placeholder="Too tired after work" maxlength={300} />
        </Field>
        <Field label="If that happens, I will">
          <Input bind:value={plan} placeholder="Run in the morning instead" maxlength={300} />
        </Field>
      {/if}
    </div>
  </form>
  {#snippet footer()}
    {#if initial}<Button variant="danger" class="mr-auto" onclick={remove}>Delete</Button>{/if}
    <Button variant="ghost" icon={Sparkles} class={initial ? '' : 'mr-auto'} disabled={!title.trim()}
      onclick={() => { open = false; void sharpen({ ...patch, id: initial?.id }); }}>Sharpen with agent</Button>
    <Button variant="primary" type="submit" form={formId} disabled={invalid}>{initial ? 'Save' : 'Add goal'}</Button>
  {/snippet}
</Dialog>
