<script lang="ts">
import { untrack } from "svelte";
import type { HabitPatch } from "#lib/api/habits.ts";
import type { Habit } from "#lib/api/types.ts";
import {
  maxHabitAmount,
  maxSegments,
  maxSlots,
  ratingScale,
  type Schedule,
  schedule,
  scheduleFields,
  slotPresets,
  type Tracking,
  weekdays,
} from "#lib/domain/habits.ts";
import GoalPicker from "#lib/features/goals/GoalPicker.svelte";
import { goals } from "#lib/stores/goals.svelte.ts";
import { habits } from "#lib/stores/habits.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import ConfirmDialog from "#lib/ui/ConfirmDialog.svelte";
import Dialog from "#lib/ui/Dialog.svelte";
import Field from "#lib/ui/Field.svelte";
import Input from "#lib/ui/Input.svelte";
import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
import Stepper from "#lib/ui/Stepper.svelte";
import ToggleGroup from "#lib/ui/ToggleGroup.svelte";

import { lookColor } from "#lib/features/icons/icons.ts";
import IconBadge from "#lib/features/icons/IconBadge.svelte";
import HabitRing from "./HabitRing.svelte";
import LookPicker from "#lib/features/icons/LookPicker.svelte";

let { habit, open = $bindable() }: { habit?: Habit; open: boolean } = $props();
const formId = $props.id();
const initial = untrack(() => habit);
let title = $state(initial?.title ?? "");
let icon = $state(initial?.icon ?? "target");
let hue = $state(initial?.hue);
let direction = $state(initial?.negative ? "avoid" : "build");
let quit = $state(initial?.quit ?? true);
let appearance = $derived({ icon, hue, negative: direction === "avoid" });
let tracking = $state<Tracking>(
  initial?.rating
    ? "rating"
    : (initial?.amountGoal ?? 1) > 1 && initial?.slots.length === 1
      ? "count"
      : "check",
);
// Places in the routine; a new one goes last unless it keeps an old rank.
let slots = $state<{ label: string; rank?: string }[]>(
  untrack(
    () =>
      initial?.slots.map((s) => ({ label: s.label ?? "", rank: s.rank })) ?? [
        { label: "" },
      ],
  ),
);
/** Changes how many times a day, keeping labels the user wrote. */
function resize(n: number) {
  n = Math.max(1, Math.min(maxSlots, Math.round(n) || 1));
  const preset = slotPresets(slots.length).join();
  const keep = slots.map((s) => s.label).join() !== preset;
  const labels = slotPresets(n);
  slots = labels.map((label, i) => ({
    label: n === 1 ? "" : keep ? (slots[i]?.label ?? label) : label,
    rank: slots[i]?.rank,
  }));
}
let kind = $derived<Tracking>(direction === "build" ? tracking : "check");
let amountGoal = $state(
  initial?.rating ? 2 : Math.max(2, initial?.amountGoal ?? 2),
);
let amountStep = $state(initial?.amountStep ?? 1);
let unit = $state(initial?.unit ?? "");
let segmented = $state(initial?.segmented ?? false);
let canSegment = $derived(amountGoal <= maxSegments);
let bar = $state(initial?.rating ? initial.amountGoal : 3);
const start: Schedule = initial ? schedule(initial) : { repeat: "daily" };
let mode = $state(start.repeat);
// Only a habit to build repeats every few days.
let repeat = $derived(
  direction === "avoid" && mode === "every" ? "daily" : mode,
);
// Several times a day suit a daily check-off; anything else takes one place.
let timed = $derived(kind === "check" && repeat !== "weekly");
let places = $derived(timed ? slots : [{ ...slots[0], label: "" }]);
let dayGoal = $derived(
  kind === "count" ? amountGoal : kind === "rating" ? bar : places.length,
);

let mask = $state(start.repeat === "days" ? start.days : 31);
let goal = $state(start.repeat === "weekly" ? start.goal : 3);
/** The days a weekly goal is planned for, shown in the daily list. */
let plannedMask = $state(start.repeat === "weekly" ? start.days : 0);
let every = $state(start.repeat === "every" ? start.every : 2);
let startOn = $state(initial?.startOn ?? clock.today);
let goalId = $state(initial?.goalId ?? "");
let deleting = $state(false);
let busy = $state(false);
let fields = $derived(
  scheduleFields(
    repeat === "days"
      ? { repeat, days: mask }
      : repeat === "weekly"
        ? { repeat, goal, days: plannedMask }
        : repeat === "every"
          ? { repeat, every }
          : { repeat },
  ),
);
let changed = $derived(
  !!initial &&
    (["weeklyGoal", "weekdays", "every"] as const).some(
      (k) => initial[k] !== fields[k],
    ),
);
const dayIndexes = (m: number) =>
  weekdays.flatMap((_, i) => (m & (1 << i) ? [i] : []));
const dayMask = (indexes: number[]) =>
  indexes.reduce((m, i) => m | (1 << i), 0);

async function commit(action: () => Promise<boolean>) {
  if (busy) return;
  busy = true;
  if (await action()) open = false;
  busy = false;
}

function save(e: SubmitEvent) {
  e.preventDefault();
  const input: HabitPatch = {
    title,
    icon,
    hue: hue ?? null,
    amountGoal: dayGoal,
    amountStep: kind === "count" ? amountStep : 1,
    unit: unit.trim() || null,
    negative: direction === "avoid",
    quit: direction === "avoid" && quit,
    rating: kind === "rating",
    segmented: kind === "count" && canSegment && segmented,
    slots: places.map((s) => ({
      label: s.label.trim() || undefined,
      rank: s.rank,
    })),
    startOn,
    goalId: goalId || null,
    ...fields,
  };
  void commit(() =>
    initial ? habits.update(initial.id, input) : habits.create(input),
  );
}

/** Archives from today, or restores: the days in between become a day off. */
function archive(h: Habit) {
  void commit(() =>
    habits.update(
      h.id,
      h.endOn
        ? { endOn: null, restoreOn: clock.today }
        : { endOn: clock.today },
    ),
  );
}
</script>

<Dialog bind:open title={initial ? 'Edit habit' : 'New habit'}>
  <form id={formId} class="flex flex-col gap-5" onsubmit={save}>
    <div class="flex flex-col gap-2">
      <Input aria-label="Habit name" bind:value={title} placeholder={direction === 'avoid' ? 'Late-night scrolling' : 'Habit name'} required maxlength={160} />
      <LookPicker bind:icon bind:hue negative={appearance.negative} />
    </div>
    {#if !initial}
      <Field label="Type" hint={direction === 'avoid' ? 'Each scheduled day counts unless you log a slip.' : 'Check in each time you do it.'}>
        <SegmentedControl label="Habit type" bind:value={direction} options={[{value:'build',label:'Build'}, {value:'avoid',label:'Avoid'}]} />
      </Field>
    {/if}
    {#if direction === 'avoid'}
      <Field label="Slips" hint={quit ? 'Any slip resets the streak, for something you quit for good.' : 'One slip is forgiven, two in a row end the streak.'}>
        <SegmentedControl label="Slips" bind:value={() => (quit ? 'quit' : 'cut'), (v) => (quit = v === 'quit')} options={[{value:'quit',label:'Quit'}, {value:'cut',label:'Cut back'}]} />
      </Field>
    {:else}
      <div class="flex flex-col gap-3">
        <Field label="Tracking">
          <SegmentedControl label="Tracking" bind:value={tracking} options={[{value:'check',label:'Check off'}, {value:'count',label:'Count'}, {value:'rating',label:`Rate 1-${ratingScale}`}]} />
        </Field>
        {#if kind === 'count'}
          <Field label="Amount per day" inline>
            <Stepper label="Amount per day" min={2} max={maxHabitAmount} bind:value={amountGoal} />
          </Field>
          <Field label="Unit" inline>
            <Input bind:value={unit} placeholder="e.g. glasses" maxlength={20} list="habit-units" class="w-36" />
            <datalist id="habit-units">{#each ['glasses','pages','minutes','steps','reps','ml'] as suggestion}<option value={suggestion}></option>{/each}</datalist>
          </Field>
          <Field label="Amount per tap" inline>
            <Stepper label="Amount per tap" min={1} max={amountGoal} bind:value={amountStep} />
          </Field>
          {#if canSegment}
            <Field label="Show as" inline>
              <SegmentedControl label="Show as" bind:value={() => (segmented ? 'segments' : 'counter'), (v) => (segmented = v === 'segments')} options={[{value:'counter',label:'Counter'}, {value:'segments',label:'Segments'}]} />
            </Field>
          {/if}
          {@const segments = canSegment && segmented ? amountGoal : 0}
          <div class="flex items-center gap-3 rounded-lg bg-(--tint)/6 p-2" aria-label="Habit preview" style:--tint={lookColor(appearance)}>
            <IconBadge look={appearance} />
            <div class="min-w-0 flex-1"><p class="truncate font-medium">{title || 'Habit name'}</p>{#if !segments}<p class="truncate text-sm text-fg-muted">0 / {amountGoal} {unit}</p>{/if}</div>
            <HabitRing value={segments ? amountStep / amountGoal : 0} {segments} color="var(--tint)" class="size-10 text-sm font-semibold text-[color-mix(in_oklab,var(--tint)_70%,var(--color-fg))]">{#if !segments}+{amountStep}{/if}</HabitRing>
          </div>
        {:else if timed}
          <Field label="Times a day" inline hint={slots.length > 1 ? 'Each time is its own step in your routine. The day counts once all are done.' : undefined}>
            <Stepper label="Times a day" min={1} max={maxSlots} bind:value={() => slots.length, resize} />
          </Field>
          {#if slots.length > 1}
            <div class="grid grid-cols-2 gap-2">
              {#each slots as slot, i}
                <Input aria-label="Time {i + 1} name" bind:value={slot.label} placeholder="Time {i + 1}" maxlength={40} />
              {/each}
            </div>
          {/if}
        {:else if kind === 'rating'}
          <Field label="Good day from" inline hint="Rate each day from 1 to {ratingScale}. A {bar} or higher counts toward your streak and daily target.">
            <Stepper label="Good day from" min={1} max={ratingScale} bind:value={bar} />
          </Field>
        {/if}
        {#if initial && dayGoal !== initial.amountGoal}<p class="text-sm text-fg-subtle">Days already logged keep their original goal.</p>{/if}
      </div>
    {/if}
    <div class="flex flex-col gap-3">
      <Field label="Repeat">
        <SegmentedControl label="Repeat" bind:value={() => repeat, (v) => (mode = v)} options={[{value:'daily',label:'Daily'}, {value:'days',label:'Set days'}, {value:'weekly',label:'Weekly'}, ...(direction === 'avoid' ? [] : [{value:'every',label:'Interval'}])]} />
      </Field>
      {#if repeat === 'days'}
        <Field label="On" error={mask ? undefined : 'Choose at least one day.'}>
          <ToggleGroup label="Days" options={weekdays.map((d, i) => ({ value: i, label: d }))} bind:value={() => dayIndexes(mask), (days) => (mask = dayMask(days))} />
        </Field>
      {:else if repeat === 'weekly'}
        <Field label="Days a week" hint="Any {goal} {goal === 1 ? 'day' : 'days'} from Monday to Sunday. Tracked separately from your daily target.">
          <SegmentedControl label="Days a week" bind:value={() => String(goal), (v) => (goal = Number(v))} options={weekdays.map((_, i) => ({ value: String(i + 1), label: String(i + 1) }))} />
        </Field>
        <Field label="Usually on" hint={plannedMask ? 'Shows in your daily list on these days. Skipping one is fine: only the week counts.' : 'Optional: plan days to see it in your daily list.'}>
          <ToggleGroup label="Planned days" options={weekdays.map((d, i) => ({ value: i, label: d }))} bind:value={() => dayIndexes(plannedMask), (days) => (plannedMask = dayMask(days))} />
        </Field>
      {:else if repeat === 'every'}
        <Field label="Every" inline hint="Due {every} days after it was last done, and until it is done again.">
          <Stepper label="Days between" min={2} max={365} bind:value={every} />
        </Field>
      {/if}
      {#if changed}<p class="text-sm text-fg-subtle">Changing the schedule recalculates past scores. Your check-ins are kept.</p>{/if}
    </div>
    {#if goals.active.length || goalId}
      <Field label="Supports goal" hint="Time and check-ins on this habit count as effort toward the goal.">
        <GoalPicker bind:value={goalId} />
      </Field>
    {/if}
    {#if !initial}
      <Field label="Start date" inline>
        <Input type="date" min="1000-01-01" max={clock.today} bind:value={startOn} required class="w-44" />
      </Field>
    {:else}
      <div class="flex items-center gap-3 border-t border-border pt-4">
        <p class="flex-1 text-sm text-fg-subtle">{initial.endOn ? `Archived ${initial.endOn}. Restore to start tracking again today.` : 'Archive to stop tracking from today. Past days and calendar blocks are kept.'}</p>
        <Button disabled={busy} onclick={() => archive(initial)}>{initial.endOn ? 'Restore' : 'Archive'}</Button>
      </div>
    {/if}
  </form>
  {#snippet footer()}
    {#if initial}<Button variant="danger" class="mr-auto" disabled={busy} onclick={() => (deleting = true)}>Delete</Button>{/if}
    <Button type="submit" form={formId} variant="primary" disabled={busy || !title.trim() || (repeat === 'days' && !mask)}>{initial ? 'Save' : 'Add habit'}</Button>
  {/snippet}
</Dialog>

{#if initial}
  <ConfirmDialog
    bind:open={deleting}
    title="Delete {initial.title}?"
    message="Its entire history and all its time blocks go too. This can't be undone."
    action="Delete habit"
    {busy}
    onconfirm={() => commit(() => habits.remove(initial.id))}
  />
{/if}
