<script lang="ts">
import CalendarPlus from "@lucide/svelte/icons/calendar-plus";
import ChartNoAxesColumn from "@lucide/svelte/icons/chart-no-axes-column";
import Layers from "@lucide/svelte/icons/layers";
import Ungroup from "@lucide/svelte/icons/ungroup";
import Pencil from "@lucide/svelte/icons/pencil";
import Play from "@lucide/svelte/icons/play";
import Square from "@lucide/svelte/icons/square";
import Timer from "@lucide/svelte/icons/timer";
import SkipForward from "@lucide/svelte/icons/skip-forward";
import SlidersHorizontal from "@lucide/svelte/icons/sliders-horizontal";
import TreePalm from "@lucide/svelte/icons/tree-palm";
import Undo2 from "@lucide/svelte/icons/undo-2";
import Clock from "@lucide/svelte/icons/clock";
import { goto } from "$app/navigation";
import type { Occurrence } from "#lib/api/types.ts";
import { clockTime } from "#lib/domain/dates.ts";
import {
  cadence,
  dayOffOn,
  progress,
  type TrackedHabit,
  tracking,
} from "#lib/domain/habits.ts";
import {
  addBlockFor,
  calendar,
} from "#lib/features/calendar/calendar.svelte.ts";
import { sessionUi } from "#lib/features/sessions/sessionUi.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { sessions } from "#lib/stores/sessions.svelte.ts";
import type { Snippet } from "svelte";
import RowMenu from "#lib/ui/RowMenu.svelte";
import type { RowAction } from "#lib/ui/types.ts";
import AmountEditor from "./AmountEditor.svelte";
import AmountPanel from "./AmountPanel.svelte";
import DayOffEditor from "./DayOffEditor.svelte";
import { resume } from "./daysOff.ts";
import IconBadge from "#lib/features/icons/IconBadge.svelte";
import HabitEditor from "./HabitEditor.svelte";
import HabitReport from "./HabitReport.svelte";

let {
  habit,
  day,
  select,
  children,
  times,
  miss,
  stacking,
}: {
  /** The day's time blocks for the habit. */
  times: Occurrence[];
  /** Letting the row go for the day as a miss, or taking that back; absent when done. */
  miss?: { missed: boolean; run: () => void };
  /** Stacking this time of day onto the one above, or out of its stack. */
  stacking?: { stacked: boolean; run: () => void };
  habit: TrackedHabit;
  day: string;
  select?: (d: string) => void;
  children: Snippet;
} = $props();
let editing = $state(false);
let takingOff = $state(false);
/** The habit's own day off covering the shown day, which Resume ends. */
let off = $derived(
  dayOffOn(
    habit.daysOff.filter((d) => d.habitId === habit.id),
    day,
  ),
);
let history = $state(false);
let amount = $state(false);
let measured = $derived(tracking(habit, progress(habit, day)) === "count");
async function openBlock(o: Occurrence) {
  calendar.anchor = day;
  await goto("/calendar");
  calendar.selectEntry(o);
}

let actions = $derived<RowAction[]>(
  [
    {
      label: "Edit amount",
      icon: SlidersHorizontal,
      visible: measured,
      menuOnly: true,
      run: () => (amount = true),
    },
    {
      // Skipping a planned day of a weekly goal is no miss: the week counts.
      label: miss?.missed
        ? "Back on for today"
        : habit.weeklyGoal
          ? "Skip"
          : "Not today",
      icon: miss?.missed ? Undo2 : SkipForward,
      visible: !!miss && day <= clock.today,
      run: () => miss?.run(),
    },
    {
      label: sessions.isRunning({ habitId: habit.id })
        ? "Stop session"
        : "Start session",
      icon: sessions.isRunning({ habitId: habit.id }) ? Square : Play,
      visible: day === clock.today,
      run: () => void sessions.toggle({ habitId: habit.id }),
    },
    {
      label: "Log time",
      icon: Timer,
      visible: day === clock.today,
      run: () => sessionUi.log({ habitId: habit.id }),
    },
    {
      label: stacking?.stacked ? "Unstack" : "Stack with the one above",
      icon: stacking?.stacked ? Ungroup : Layers,
      visible: !!stacking,
      run: () => stacking?.run(),
    },
    ...times.map((block) => ({
      label: `Open ${clockTime(new Date(block.start))} - ${clockTime(new Date(block.end))}`,
      icon: Clock,
      visible: true,
      run: () => void openBlock(block),
    })),
    {
      label: "Schedule time",
      icon: CalendarPlus,
      visible: !habit.endOn,
      run: () => void addBlockFor({ habitId: habit.id }, day),
    },
    {
      label: "View history",
      icon: ChartNoAxesColumn,
      visible: true,
      run: () => (history = true),
    },
    {
      label: "Edit habit",
      icon: Pencil,
      visible: true,
      run: () => (editing = true),
    },
    {
      label: off ? "Resume habit" : "Take days off",
      icon: TreePalm,
      visible: !habit.endOn,
      run: () => (off ? void resume(off, clock.today) : (takingOff = true)),
    },
  ].filter((item) => item.visible),
);
</script>

{#snippet leading()}<IconBadge look={habit} />{/snippet}
{#snippet panel()}<AmountPanel {habit} {day} />{/snippet}

<RowMenu name={habit.title} subtitle="{habit.negative ? 'Avoid' : 'Build'} · {cadence(habit)}" {leading} panel={measured ? panel : undefined} {actions}>
  {@render children()}
</RowMenu>
{#if amount}<AmountEditor {habit} {day} bind:open={amount} />{/if}
{#if editing}<HabitEditor {habit} bind:open={editing} />{/if}
{#if takingOff}<DayOffEditor habitId={habit.id} start={day} bind:open={takingOff} />{/if}
{#if history}<HabitReport {habit} {day} {select} bind:open={history} />{/if}
