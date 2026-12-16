<script lang="ts">
import Check from "@lucide/svelte/icons/check";
import Minus from "@lucide/svelte/icons/minus";
import ShieldCheck from "@lucide/svelte/icons/shield-check";
import ShieldX from "@lucide/svelte/icons/shield-x";
import Clock from "@lucide/svelte/icons/clock";
import { lookColor } from "#lib/features/icons/icons.ts";
import HabitActions from "./HabitActions.svelte";
import IconBadge from "#lib/features/icons/IconBadge.svelte";
import HabitRing from "./HabitRing.svelte";
import RatingPicker from "./RatingPicker.svelte";
import StreakBadge from "./StreakBadge.svelte";
import { pop } from "#lib/ui/pop.ts";
import type { HabitDay, Occurrence } from "#lib/api/types.ts";
import { weekDays } from "#lib/domain/calendar.ts";
import { clockTime } from "#lib/domain/dates.ts";
import {
  atStake,
  cadence,
  schedule,
  isDone,
  letGo,
  maxSegments,
  progress,
  ratingScale,
  sameDay,
  share,
  slipped,
  slotDone,
  slotLabel,
  slotMissed,
  streak,
  type TrackedHabit,
  tapped,
  tracking,
} from "#lib/domain/habits.ts";
import { habits } from "#lib/stores/habits.svelte.ts";
import { toasts } from "#lib/ui/toast.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";

let {
  habit,
  slot = 0,
  day,
  times,
  next = false,
  settle,
  select,
  stacking,
}: {
  habit: TrackedHabit;
  /** The time of day this row stands for. */
  slot?: number;
  day: string;
  /** The day's time blocks for the habit, by start. */
  times: Occurrence[];
  /** The first open step of today's routine: where to start. */
  next?: boolean;
  /** Called when this row gets done, before it moves down. */
  settle?: () => void;
  /** Shows another day, from the history; without it the history is read-only. */
  select?: (day: string) => void;
  /** Stacking this row onto the one above, or out of its stack. */
  stacking?: { stacked: boolean; run: () => void };
} = $props();
const uid = $props.id();
let entry = $derived(progress(habit, day));
let kind = $derived(tracking(habit, entry));
let done = $derived(slotDone(habit, entry, slot));
let missed = $derived(slotMissed(entry, slot));
let label = $derived(slotLabel(habit, slot));
let name = $derived(label ? `${habit.title} (${label})` : habit.title);
let week = $derived(weekDays(day, 1));
let doneDays = $derived(
  habit.weeklyGoal ? week.map((d) => isDone(habit, d, clock.today)) : [],
);
let count = $derived(doneDays.filter(Boolean).length);
let run = $derived(streak(habit, day));
let risk = $derived(atStake(habit, day, clock.today));
let segments = $derived(
  kind === "count" && habit.segmented && entry.goal <= maxSegments
    ? entry.goal
    : 0,
);
let counter = $derived(kind === "count" && !segments);
let pulse = $state(0);
let rating = $state(false);

function rated(value: number) {
  if (!done && value >= entry.goal) settle?.();
  rating = false;
}

let undo: number | undefined;
/** Saves the day, offering Undo when the row finishes, reopens or is let go. */
function commit(after: HabitDay, message: string) {
  const { id } = habit;
  const date = day;
  const before = entry;
  if (undo) toasts.dismiss(undo);
  void habits.save(habit, date, after);
  if (!message) return;
  const still = clock.stillOn(date);
  undo = toasts.show(
    `${name}: ${message}${still ? `, counted for ${still}` : ""}`,
    {
      action: {
        label: "Undo",
        run: () => {
          const current = habits.all.find((h) => h.id === id);
          if (current && sameDay(progress(current, date), after))
            void habits.save(current, date, before);
        },
      },
    },
  );
}

function activate() {
  if (kind === "rating") {
    rating = !rating;
    return;
  }
  const after = tapped(habit, entry, slot);
  if (sameDay(after, entry)) return;
  const finished = slotDone(habit, after, slot);
  if (!done && finished) settle?.();
  pulse++;
  commit(
    after,
    done === finished
      ? ""
      : done
        ? habit.negative
          ? "slip logged"
          : "reopened"
        : "complete",
  );
}

/** Lets this time go for the day ("Not today", a miss), or takes it back. */
function miss() {
  commit(letGo(entry, slot, !missed), missed ? "back on" : "not today");
}

let slip = $derived(slipped(habit, entry));
let checkbox = $derived(kind === "check" || kind === "times");
let action = $derived(
  kind === "rating"
    ? "Rate"
    : kind === "count"
      ? `Add ${habit.amountStep} to`
      : habit.negative
        ? "Avoid"
        : "Complete",
);
</script>

<div style:--tint={lookColor(habit)} class="group/row grid grid-cols-[minmax(0,1fr)_auto] items-center rounded-lg pl-2 [@media(min-width:900px)_and_(pointer:fine)]:pr-3 transition-colors duration-100 hover:bg-hover active:bg-(--tint)/10">
  <HabitActions {habit} {day} {select} {times} {stacking} miss={habit.negative || (done && !missed) ? undefined : { missed, run: miss }}>
    <button type="button" role={checkbox ? 'checkbox' : 'button'} aria-checked={checkbox ? done : undefined} aria-expanded={kind === 'rating' ? rating : undefined}
      aria-label="{action} {name}" aria-describedby="status-{uid}{times.length ? ` schedule-${uid}` : ''}"
      class="row-main group flex min-h-15 items-center gap-3 rounded-lg py-2 text-left"
      onclick={activate}>
      <IconBadge look={habit} />
      <span class="min-w-0 flex-1">
        <span class="flex flex-wrap items-center gap-x-2">
          <span class="font-medium [overflow-wrap:anywhere] {missed ? 'text-fg-muted' : ''}">{habit.title}</span>
          {#if label}<span class="text-sm text-fg-muted">{label}</span>{/if}
          {#if times.length}
            <span id="schedule-{uid}" class="inline-flex items-center gap-1 text-xs text-fg-muted tabular-nums">
              <span class="sr-only">Scheduled at </span><Clock class="size-3" />{clockTime(new Date(times[0].start))}{#if times.length > 1} +{times.length - 1}{/if}
            </span>
          {/if}
        </span>
        <span id="status-{uid}" class="mt-0.5 flex flex-wrap items-center gap-x-2.5 gap-y-1 text-sm text-fg-muted">
          {#if next}<span class="font-medium text-(--tint)">Up next</span>{/if}
          {#if missed}<span>{habit.weeklyGoal ? 'Skipped' : 'Not today'}</span>{/if}
          {#if kind === 'times'}<span class="tabular-nums">{entry.amount}/{entry.goal} today</span>{/if}
          {#if run.count}<span class="sr-only">{run.count}-{habit.weeklyGoal ? 'week' : 'day'} streak</span>{/if}
          {#if risk && run.fragile}
            <span class={clock.evening ? 'font-medium text-streak' : ''}>Don't miss twice</span>
          {/if}
          {#if counter}
            <span class="tabular-nums [overflow-wrap:anywhere]" aria-live="polite"><span class="font-medium text-fg">{entry.amount}</span> / {entry.goal} {habit.unit}</span>
          {:else if kind === 'rating'}
            <span class="tabular-nums" aria-live="polite">{#if entry.amount}<span class="font-medium text-fg">{entry.amount}</span> / {ratingScale}{:else}Not rated{/if}</span>
          {/if}
          {#if habit.negative}
            <span class={done ? '' : 'text-danger'}>{done ? 'Avoided' : 'Slip logged'}</span>
          {/if}
          {#if habit.weeklyGoal}
            <span class="flex items-center gap-1.5 tabular-nums">
              <span class="flex gap-[3px]" aria-hidden="true">
                {#each week as d, i (d)}
                  <span class="size-1.5 rounded-full {doneDays[i] ? 'bg-habit-fill' : d > clock.today ? 'bg-fill' : 'bg-fill-strong'}"></span>
                {/each}
              </span>
              {count}/{habit.weeklyGoal} this week
            </span>
          {:else if schedule(habit).repeat !== 'daily'}<span>{cadence(habit)}</span>{/if}
        </span>
      </span>
      <HabitRing value={kind === 'times' ? Number(done) : share(habit, entry)} {slip} {segments} color="var(--tint)"
        class="size-10 text-sm font-semibold transition-transform group-hover:[--track:color-mix(in_oklab,var(--tint)_55%,transparent)] group-active:scale-90 {checkbox ? '' : 'text-[color-mix(in_oklab,var(--tint)_70%,var(--color-fg))]'}">
        {#if slip}
          <ShieldX class="size-5" />
        {:else if missed && !done}
          <Minus class="size-5 text-fg-subtle" strokeWidth={2.5} />
        {:else if kind === 'rating'}
          {#if entry.amount}{entry.amount}{/if}
        {:else if done}
          {#if habit.negative}<ShieldCheck class="size-5" />{:else}<span class="contents" in:pop={{ duration: 260, from: 0.4 }}><Check class="size-5" strokeWidth={3} /></span>{/if}
        {:else if counter}+{habit.amountStep}{/if}
        <StreakBadge {habit} {day} class="absolute -right-2 -bottom-1.5" />
        {#if pulse && counter}
          {#key pulse}<span class="pointer-events-none absolute top-0 animate-[amount-up_550ms_ease-out_forwards] text-xs text-(--tint)">+{habit.amountStep}</span>{/key}
        {/if}
      </HabitRing>
    </button>
  </HabitActions>
  {#if rating}
    <div class="col-span-full pb-3 pl-13">
      <RatingPicker {habit} {day} onrate={rated} />
    </div>
  {/if}
</div>

<style>
  @keyframes -global-amount-up {
    from { opacity: 1; transform: translateY(-50%); }
    to { opacity: 0; transform: translateY(-150%); }
  }
</style>
