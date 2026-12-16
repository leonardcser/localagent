<script lang="ts">
import ArrowRight from "@lucide/svelte/icons/arrow-right";
import Ban from "@lucide/svelte/icons/ban";
import Check from "@lucide/svelte/icons/check";
import CornerDownRight from "@lucide/svelte/icons/corner-down-right";
import CornerLeftUp from "@lucide/svelte/icons/corner-left-up";
import Pencil from "@lucide/svelte/icons/pencil";
import Play from "@lucide/svelte/icons/play";
import Plus from "@lucide/svelte/icons/plus";
import Square from "@lucide/svelte/icons/square";
import Timer from "@lucide/svelte/icons/timer";
import Trash2 from "@lucide/svelte/icons/trash-2";
import Undo2 from "@lucide/svelte/icons/undo-2";
import type { Goal } from "#lib/api/types.ts";
import { roughDuration } from "#lib/domain/dates.ts";
import {
  daysLeft,
  horizonLabels,
  horizons,
  pace,
  periodLabel,
  progress,
  progressLabel,
  winShare,
} from "#lib/domain/goals.ts";
import HabitRing from "#lib/features/habits/HabitRing.svelte";
import IconBadge from "#lib/features/icons/IconBadge.svelte";
import { lookColor } from "#lib/features/icons/icons.ts";
import { sessionUi } from "#lib/features/sessions/sessionUi.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { goals } from "#lib/stores/goals.svelte.ts";
import { sessions } from "#lib/stores/sessions.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import { cn } from "#lib/ui/cn.ts";
import Input from "#lib/ui/Input.svelte";
import Popover from "#lib/ui/Popover.svelte";
import RowMenu from "#lib/ui/RowMenu.svelte";
import type { RowAction } from "#lib/ui/types.ts";
import { goalUi } from "./goalUi.svelte.ts";

let { goal }: { goal: Goal } = $props();
const uid = $props.id();
let today = $derived(clock.today);
let p = $derived(progress(goal, tasks.all));
let active = $derived(goal.status === "active");
let achieved = $derived(goal.status === "achieved");
let current = $derived(today >= goal.startOn && today < goal.endOn);
// A full ring is a win: all of a commitment, 70% of a stretch goal.
let ring = $derived(achieved ? 1 : Math.min(1, p.share / winShare(goal)));
let paceText = $derived(pace(goal, p, today));
let left = $derived(daysLeft(goal, today));
let parent = $derived(
  goal.parentId ? goals.byId.get(goal.parentId) : undefined,
);
let effort = $derived(sessions.goalSpent(goal));
let running = $derived(sessions.isRunning({ goalId: goal.id }));
let when = $derived(
  achieved
    ? "Achieved"
    : goal.status === "dropped"
      ? "Dropped"
      : today >= goal.endOn
        ? "Ended"
        : today < goal.startOn
          ? "Upcoming"
          : left === 1
            ? "Last day"
            : `${left} days left`,
);
let meta = $derived(
  [
    running && { text: "Working", tone: "font-medium text-focus" },
    goal.measure !== "done" && {
      text: progressLabel(goal, p),
      tone: "font-medium text-fg",
    },
    paceText && {
      text: paceText,
      tone: paceText.includes("catch up") ? "" : "text-habit",
    },
    { text: when, tone: achieved ? "font-medium text-habit" : "" },
    effort >= 60_000 && {
      text: `${roughDuration(effort)} spent`,
      tone: "",
    },
  ].filter((part) => !!part),
);
let loggable = $derived(active && current && goal.measure === "number");
let checkable = $derived(goal.measure === "done" && goal.status !== "dropped");
let smaller = $derived(
  goal.horizon === "custom" || goal.horizon === "week"
    ? undefined
    : horizons[horizons.indexOf(goal.horizon) + 1],
);

let logOpen = $state(false);
let amount = $state("");
function log(e: Event) {
  e.preventDefault();
  const n = Number.parseFloat(amount);
  if (Number.isFinite(n) && n !== 0)
    void goals.log(goal.id, today, (goal.days[today] ?? 0) + n);
  amount = "";
  logOpen = false;
}
const setStatus = (status: Goal["status"]) =>
  void goals.update(goal.id, { status });

let actions = $derived<RowAction[]>(
  [
    {
      label: achieved ? "Reopen" : "Mark achieved",
      icon: achieved ? Undo2 : Check,
      visible: goal.status !== "dropped",
      run: () => setStatus(achieved ? "active" : "achieved"),
    },
    {
      label: "Log progress",
      icon: Plus,
      visible: loggable,
      run: () => (logOpen = true),
    },
    {
      label: running ? "Stop session" : "Start session",
      icon: running ? Square : Play,
      visible: active,
      run: () => void sessions.toggle({ goalId: goal.id }),
    },
    {
      label: "Log time",
      icon: Timer,
      visible: active,
      run: () => sessionUi.log({ goalId: goal.id }),
    },
    {
      label: `Add a ${smaller ?? ""} goal for it`,
      icon: CornerDownRight,
      visible: active && !!smaller,
      run: () =>
        goalUi.add({
          horizon: smaller,
          parentId: goal.id,
          startOn: current ? today : goal.startOn,
        }),
    },
    {
      label: `Move to next ${goal.horizon}`,
      icon: ArrowRight,
      visible: active && goal.horizon !== "custom",
      run: () => void goals.next(goal.id),
    },
    {
      label: "Edit goal",
      icon: Pencil,
      visible: true,
      run: () => goalUi.edit(goal),
    },
    {
      label: goal.status === "dropped" ? "Reopen" : "Drop goal",
      icon: goal.status === "dropped" ? Undo2 : Ban,
      visible: !achieved,
      run: () => setStatus(goal.status === "dropped" ? "active" : "dropped"),
    },
    {
      label: "Delete goal",
      icon: Trash2,
      danger: true,
      visible: true,
      run: () => goals.remove(goal.id),
    },
  ].filter((a) => a.visible),
);
</script>

{#snippet leading()}<IconBadge look={goal} />{/snippet}

{#snippet mark()}
  {#if ring >= 1}<Check class="size-5" strokeWidth={3} />{:else if loggable}<Plus class="size-4" strokeWidth={2.5} />{/if}
{/snippet}

<div style:--tint={lookColor(goal)} class={cn("group/row grid grid-cols-[minmax(0,1fr)_auto] items-center rounded-lg pl-2 transition-colors duration-100 hover:bg-hover [@media(min-width:900px)_and_(pointer:fine)]:pr-3", !active && !achieved && "opacity-60")}>
  <RowMenu name={goal.title} subtitle="{horizonLabels[goal.horizon]} · {periodLabel(goal.horizon, goal.startOn, goal.endOn, today)}" {leading} {actions}>
    <div class="flex min-h-15 items-center gap-3">
      <button type="button" class="flex min-w-0 flex-1 items-center gap-3 self-stretch py-2 text-left" aria-describedby="meta-{uid}" onclick={() => goalUi.edit(goal)}>
        <IconBadge look={goal} />
        <span class="min-w-0 flex-1">
          <span class="flex flex-wrap items-center gap-x-2">
            <span class="font-medium [overflow-wrap:anywhere]">{goal.title}</span>
            {#if goal.stretch}<span class="text-sm text-fg-muted">Stretch</span>{/if}
          </span>
          <!-- One line of facts that wraps as a sentence on narrow screens. -->
          <span id="meta-{uid}" class="mt-0.5 block text-sm text-fg-muted tabular-nums">
            <!-- Parts never split; each dot stays with the part before it. -->
            {#each meta as part, i (part.text)}{#if i}{'\u00a0· '}{/if}<span class={cn('whitespace-nowrap', part.tone)}>{part.text}</span>{/each}{#if parent}{'\u00a0· '}<span class="inline-flex max-w-full items-center gap-1 align-bottom"><CornerLeftUp class="size-3 shrink-0" /><span class="truncate">{parent.title}</span></span>{/if}
          </span>
        </span>
      </button>

      <!-- The ring does the goal's one action: log toward it, or mark it achieved. -->
      {#if loggable}
        <Popover bind:open={logOpen} align="end">
          {#snippet trigger({ props })}
            <button {...props} type="button" aria-label="Log progress on {goal.title}" class="group grid shrink-0 place-items-center">
              <HabitRing value={ring} color="var(--tint)" class="size-10 text-[color-mix(in_oklab,var(--tint)_70%,var(--color-fg))] transition-transform group-hover:[--track:color-mix(in_oklab,var(--tint)_55%,transparent)] group-active:scale-90">{@render mark()}</HabitRing>
            </button>
          {/snippet}
          <form class="flex items-center gap-2" onsubmit={log}>
            <Input type="number" inputmode="decimal" step="any" bind:value={amount} placeholder="Amount" aria-label="Amount to add today" class="w-28" autofocus />
            {#if goal.unit}<span class="text-sm text-fg-muted">{goal.unit}</span>{/if}
            <Button size="md" variant="primary" type="submit">Add</Button>
          </form>
        </Popover>
      {:else if checkable}
        <button type="button" role="checkbox" aria-checked={achieved} aria-label="{goal.title} achieved" class="group grid shrink-0 place-items-center"
          onclick={() => setStatus(achieved ? 'active' : 'achieved')}>
          <HabitRing value={ring} color="var(--tint)" class="size-10 transition-transform group-hover:[--track:color-mix(in_oklab,var(--tint)_55%,transparent)] group-active:scale-90">{@render mark()}</HabitRing>
        </button>
      {:else}
        <HabitRing value={ring} color="var(--tint)" class="size-10">{@render mark()}</HabitRing>
      {/if}
    </div>
  </RowMenu>
</div>
