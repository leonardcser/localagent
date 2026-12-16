<script lang="ts">
import { setTarget } from "#lib/api/habits.ts";
import { maxFocus } from "#lib/domain/day.ts";
import { dayScore } from "#lib/domain/habits.ts";
import ProgressBar from "#lib/features/today/ProgressBar.svelte";
import { clock } from "#lib/stores/clock.svelte.ts";
import { habits } from "#lib/stores/habits.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Dialog from "#lib/ui/Dialog.svelte";
import Field from "#lib/ui/Field.svelte";
import SegmentedControl from "#lib/ui/SegmentedControl.svelte";

let { open = $bindable() }: { open: boolean } = $props();
let target = $state(habits.target);
let focus = $state(tasks.focusTarget);
let busy = $state(false);
let total = $derived(
  dayScore(habits.all, clock.today, clock.today, target).total,
);
let required = $derived(Math.ceil((target * total) / 100));
async function save() {
  busy = true;
  if (focus !== tasks.focusTarget) void tasks.setFocusTarget(focus);
  if (
    target === habits.target ||
    (await habits.change(() => setTarget(target)))
  )
    open = false;
  busy = false;
}
</script>

<Dialog bind:open title="Daily targets">
  <div class="flex flex-col gap-5">
    <p class="text-fg-muted">A day is won when you reach your habit target and finish enough of your focus tasks. Neither has to be perfect.</p>
    <div class="flex flex-col gap-2">
      <Field label="Habits" id="habit-target" hint="The share of your scheduled habits. Weekly goals have their own progress.">
        <div class="flex items-center gap-4 font-semibold tabular-nums">
          <input id="habit-target" type="range" min="1" max="100" step="1" bind:value={target} class="h-ctl-md min-w-0 flex-1 accent-accent" />
          <span class="w-14 text-right text-lg">{target}%</span>
        </div>
      </Field>
      <SegmentedControl label="Presets" bind:value={() => String(target), (v) => (target = Number(v))} options={[50, 70, 80, 90, 100].map((n) => ({ value: String(n), label: `${n}%` }))} />
    </div>
    {#if total}
      <div class="flex flex-col gap-2 rounded-lg bg-fill p-3">
        <p class="text-sm text-fg-muted">Today, {required} of {total} habits would reach it.</p>
        <ProgressBar {total} done={required} {required} label="Target preview" />
      </div>
    {/if}
    <Field label="Focus tasks" hint="How many of the day's focus tasks win it. With fewer set, all of them.">
      <SegmentedControl label="Focus tasks" bind:value={() => String(focus), (v) => (focus = Number(v))} options={Array.from({ length: maxFocus }, (_, i) => ({ value: String(i + 1), label: `${i + 1} of ${maxFocus}` }))} />
    </Field>
  </div>
  {#snippet footer()}
    <Button variant="primary" disabled={busy} onclick={save}>Save</Button>
  {/snippet}
</Dialog>
