<script lang="ts">
import CalendarIcon from "@lucide/svelte/icons/calendar";
import ChevronLeft from "@lucide/svelte/icons/chevron-left";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import Plus from "@lucide/svelte/icons/plus";
import { onMount, tick } from "svelte";
import { MediaQuery } from "svelte/reactivity";
import {
  atMinutes,
  type CalendarView,
  daysTouched,
  formatMinutes,
  monthGrid,
  periodTitle,
  shiftAnchor,
  shortMonthTitle,
  viewDays,
} from "#lib/domain/calendar.ts";
import { addDays } from "#lib/domain/dates.ts";
import { dueFields } from "#lib/domain/taskDates.ts";
import { areasOf } from "#lib/domain/taskView.ts";
import {
  floatDetail,
  showPageDetail,
} from "#lib/features/shell/detail.svelte.ts";
import { palette } from "#lib/features/shell/palette.svelte.ts";
import { taskUi } from "#lib/features/tasks/taskUi.svelte.ts";
import { calendars } from "#lib/stores/calendars.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { entries } from "#lib/stores/entries.svelte.ts";
import { habits } from "#lib/stores/habits.svelte.ts";
import { tags } from "#lib/stores/tags.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import { weekStart as weekPreference } from "#lib/stores/weekStart.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Calendar from "#lib/ui/Calendar.svelte";
import Dialog from "#lib/ui/Dialog.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import Page from "#lib/ui/Page.svelte";
import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
import Toolbar from "#lib/ui/Toolbar.svelte";
import CalendarContextMenu from "./CalendarContextMenu.svelte";
import CalendarFilter from "./CalendarFilter.svelte";
import {
  calendar,
  moveOccurrence,
  removeOccurrence,
  type Selection,
} from "./calendar.svelte.ts";
import ColorMenu from "./ColorMenu.svelte";
import { filterTasks, shows } from "./filter.ts";
import Inspector from "./Inspector.svelte";
import {
  buildItems,
  type CalendarItem,
  type EntryItem,
  itemKey,
  occurrenceId,
} from "./items.ts";
import ScopeDialog from "./ScopeDialog.svelte";
import MonthGrid from "./MonthGrid.svelte";
import TimeGrid from "./TimeGrid.svelte";
import { projects } from "#lib/stores/projects.svelte.ts";
import { sessions } from "#lib/stores/sessions.svelte.ts";
import WeekStrip from "./WeekStrip.svelte";

let weekStart = $derived(weekPreference.day);
const wide = new MediaQuery("min-width: 900px", true);

const views: { value: CalendarView; label: string }[] = [
  { value: "day", label: "Day" },
  { value: "week", label: "Week" },
  { value: "month", label: "Month" },
];

// iPhone always shows one day; the desktop remembers its view.
let view = $derived<CalendarView>(wide.current ? calendar.view : "day");
let today = $derived(clock.today);
let filter = $derived(calendar.filter);
let areas = $derived(areasOf(tasks.all, tags));
let items = $derived(
  buildItems(
    filterTasks(tasks.all, filter, tags),
    entries.byId,
    entries.occurrences,
    habits.all,
    projects.byId,
    (id) => calendars.editable(id),
    today,
  ).filter((item) => shows(item, filter)),
);
let days = $derived(
  view === "month" ? [] : viewDays(view, calendar.anchor, weekStart),
);
let weeks = $derived(
  view === "month" ? monthGrid(calendar.anchor, weekStart) : [],
);
// The phone's title shares its row with the toolbar, so it is short.
let title = $derived(
  wide.current
    ? periodTitle(view, calendar.anchor, weekStart)
    : shortMonthTitle(calendar.anchor, today),
);

let selection = $derived(calendar.selection);
let selectedKey = $derived(
  selection?.kind === "entry"
    ? itemKey(
        "entry",
        occurrenceId({
          entryId: selection.id,
          recurrenceId: selection.recurrenceId,
        }),
      )
    : taskUi.openId
      ? itemKey("task", taskUi.openId)
      : undefined,
);
let draft = $derived(selection?.kind === "draft" ? selection.draft : undefined);

// Load the entries of the period on screen; the iPhone's day view loads its
// week for the dots of the week strip.
$effect(() => {
  const shown =
    view === "month"
      ? weeks.flat()
      : viewDays("week", calendar.anchor, weekStart);
  const range = [
    atMinutes(shown[0], 0),
    atMinutes(addDays(shown[shown.length - 1], 1), 0),
  ] as const;
  void entries.cover(...range);
  void sessions.cover(...range);
});

/** Days with anything on them, for the dots of the iPhone pickers. */
let marks = $derived.by(() => {
  const set = new Set<string>();
  for (const item of items) {
    if (item.kind === "task") set.add(item.day);
    else for (const d of daysTouched(item.start, item.end)) set.add(d);
  }
  return set;
});

let scrollEl = $state<HTMLElement>();
let grid = $state<{ scrollToStart: () => void }>();
let monthOpen = $state(false);
let dragging = $state(false);

function go(step: number) {
  calendar.anchor = shiftAnchor(view, calendar.anchor, step);
}

function goToday() {
  calendar.anchor = today;
  void tick().then(() => grid?.scrollToStart());
}

function showDay(day: string) {
  calendar.anchor = day;
  calendar.view = "day";
}

/** Switching view keeps today in sight when the old period showed it. */
function setView(v: CalendarView) {
  if (v === view) return;
  const shown = viewDays(view, calendar.anchor, weekStart).filter(
    (d) => view !== "month" || d.slice(0, 7) === calendar.anchor.slice(0, 7),
  );
  if (shown.includes(today)) calendar.anchor = today;
  else if (v === "day") calendar.anchor = shown[0];
  calendar.view = v;
}

function moveTask(id: string, day: string, minutes?: number) {
  void tasks.update(
    id,
    dueFields(minutes === undefined ? day : `${day}T${formatMinutes(minutes)}`),
  );
}

function select(item: CalendarItem) {
  if (item.kind === "entry") calendar.selectEntry(item.occurrence);
  else calendar.selectTask(item.id);
}

function move(item: EntryItem, to: Parameters<typeof moveOccurrence>[1]) {
  void moveOccurrence(item, to);
}

function toggle(item: CalendarItem) {
  if (item.kind !== "task") return;
  if (item.done) void tasks.update(item.id, { status: "todo" });
  else void tasks.complete(item.id);
}

/** Start at the next half hour on the day in view. */
function newEntry() {
  const now = new Date();
  const next =
    Math.ceil((now.getHours() * 60 + now.getMinutes() + 1) / 30) * 30;
  const start = calendar.anchor === today ? Math.min(next, 23 * 60) : 9 * 60;
  calendar.draft({
    start: atMinutes(calendar.anchor, start),
    end: atMinutes(calendar.anchor, start + 60),
  });
}

// Scroll the hour grid to the working day when it appears, once the data is
// in: all-day tasks grow the sticky header, which would cover the start.
let scrolledFor = "";
$effect(() => {
  const k = view === "month" ? "" : `${view}`;
  if (!k || !grid || k === scrolledFor) return;
  if (!tasks.loaded || !entries.loaded) return;
  scrolledFor = k;
  void tick().then(() => grid?.scrollToStart());
});
$effect(() => {
  if (view === "month") scrolledFor = "";
});

// "n" (new task) drafts a task on the day on screen.
const draftTask = () => calendar.draft({ day: calendar.anchor });

onMount(() => {
  void calendars.load();
  void habits.load();
  taskUi.startNew = draftTask;
  const onkeydown = (e: KeyboardEvent) => {
    const el = e.target as HTMLElement | null;
    if (e.metaKey || e.ctrlKey || e.altKey || palette.open || !wide.current)
      return;
    // Esc closes the editor from anywhere, its own fields included.
    if (
      e.key === "Escape" &&
      calendar.selection &&
      !document.querySelector("[role=dialog]")
    ) {
      e.preventDefault();
      calendar.close();
      return;
    }
    if (
      el &&
      (el.isContentEditable ||
        ["INPUT", "TEXTAREA", "SELECT"].includes(el.tagName))
    )
      return;
    if (document.querySelector("[role=dialog]")) return;
    switch (e.key) {
      case "t":
        goToday();
        break;
      case "d":
        setView("day");
        break;
      case "w":
        setView("week");
        break;
      case "m":
        setView("month");
        break;
      case "ArrowLeft":
      case "ArrowRight":
        if (el?.closest("[role=radiogroup]")) return;
        go(e.key === "ArrowLeft" ? -1 : 1);
        break;
      case "Backspace":
      case "Delete": {
        const sel = calendar.selection;
        if (sel?.kind !== "entry") return;
        const item = items.find(
          (i): i is EntryItem =>
            i.kind === "entry" &&
            i.entry.id === sel.id &&
            i.occurrence.recurrenceId === sel.recurrenceId,
        );
        if (item?.editable) void removeOccurrence(item);
        break;
      }
      default:
        return;
    }
    e.preventDefault();
  };
  window.addEventListener("keydown", onkeydown);
  return () => {
    window.removeEventListener("keydown", onkeydown);
    if (taskUi.startNew === draftTask) taskUi.startNew = null;
  };
});

// --- iPhone: swipe between days ---------------------------------------------

let offset = $state(0);
let tracking = $state(false);
let swipe: { x: number; y: number; t: number; axis: "x" | "y" | null } | null =
  null;
let swipeEl = $state<HTMLElement>();

$effect(() => {
  const el = swipeEl;
  if (!el) return;
  const start = (e: TouchEvent) => {
    if (
      e.touches.length !== 1 ||
      (e.target as HTMLElement).closest("[data-item]")
    ) {
      swipe = null;
      return;
    }
    const t = e.touches[0];
    swipe = { x: t.clientX, y: t.clientY, t: performance.now(), axis: null };
  };
  const move = (e: TouchEvent) => {
    if (!swipe || dragging) return;
    const t = e.touches[0];
    const dx = t.clientX - swipe.x;
    const dy = t.clientY - swipe.y;
    if (!swipe.axis) {
      if (Math.abs(dx) < 10 && Math.abs(dy) < 10) return;
      swipe.axis = Math.abs(dx) > Math.abs(dy) * 1.2 ? "x" : "y";
    }
    if (swipe.axis !== "x") return;
    e.preventDefault();
    tracking = true;
    offset = dx;
  };
  const end = (e: TouchEvent) => {
    const s = swipe;
    swipe = null;
    if (!s || s.axis !== "x") return;
    const dx = (e.changedTouches[0]?.clientX ?? s.x) - s.x;
    const width = el.clientWidth;
    const fast = Math.abs(dx) / (performance.now() - s.t) > 0.4;
    tracking = false;
    if (Math.abs(dx) < width * 0.2 && !(fast && Math.abs(dx) > 30)) {
      offset = 0;
      return;
    }
    const dir = dx < 0 ? 1 : -1;
    offset = -dir * width;
    setTimeout(() => {
      tracking = true;
      calendar.anchor = shiftAnchor("day", calendar.anchor, dir);
      offset = dir * width * 0.35;
      requestAnimationFrame(() =>
        requestAnimationFrame(() => {
          tracking = false;
          offset = 0;
        }),
      );
    }, 160);
  };
  el.addEventListener("touchstart", start, { passive: true });
  el.addEventListener("touchmove", move, { passive: false });
  el.addEventListener("touchend", end);
  el.addEventListener("touchcancel", end);
  return () => {
    el.removeEventListener("touchstart", start);
    el.removeEventListener("touchmove", move);
    el.removeEventListener("touchend", end);
    el.removeEventListener("touchcancel", end);
  };
});

function detailTitle(selection: Selection): string {
  if (selection.kind === "draft") return `New ${selection.draft.mode}`;
  const entry = entries.byId.get(selection.id);
  return entry?.taskId || entry?.habitId ? "Time block" : "Event";
}

// The grid fills the pane: the drawer floats over it instead of squeezing it.
floatDetail();
showPageDetail(() =>
  selection
    ? {
        title: detailTitle(selection),
        body: inspector,
        close: () => calendar.close(),
      }
    : null,
);
</script>

<Page {title} width="full" flush bind:scrollEl class="pb-0">
  {#snippet actions()}
    {#if wide.current}
      <Toolbar label="Calendar">
        <CalendarFilter {areas} />
        <ColorMenu />
        <SegmentedControl label="View" options={views} bind:value={() => view, setView} class="mr-2 w-52" />
        <IconButton icon={ChevronLeft} variant="secondary" label="Previous {view}" shortcut="left" onclick={() => go(-1)} />
        <Button onclick={goToday}>Today</Button>
        <IconButton icon={ChevronRight} variant="secondary" label="Next {view}" shortcut="right" onclick={() => go(1)} />
      </Toolbar>
    {:else}
      <Toolbar label="Calendar">
        <Button onclick={goToday} class="mr-1">Today</Button>
        <CalendarFilter {areas} />
        <ColorMenu />
        <IconButton icon={CalendarIcon} label="Choose a day" onclick={() => (monthOpen = true)} />
        <IconButton icon={Plus} label="New calendar entry" onclick={newEntry} />
      </Toolbar>
    {/if}
  {/snippet}

  <CalendarContextMenu {items}>
  {#if view === "month"}
    <MonthGrid
      {weeks}
      month={calendar.anchor.slice(0, 7)}
      {items}
      {today}
      selected={selectedKey}
      {draft}
      onselect={select}
      oncreate={(d) => calendar.draft(d)}
      onmoveentry={move}
      onmovetask={moveTask}
      oncomplete={toggle}
      onday={showDay}
    />
  {:else}
    <div bind:this={swipeEl}>
      <TimeGrid
        bind:this={grid}
        bind:dragging
        {days}
        {items}
        worked={filter.sessions ? sessions.list : []}
        {today}
        selected={selectedKey}
        {draft}
        scroller={scrollEl}
        showHeader={wide.current && view === "week"}
        {offset}
        {tracking}
        top={wide.current ? undefined : strip}
        onselect={select}
        oncreate={(d) => calendar.draft(d)}
        onmoveentry={move}
        onmovetask={moveTask}
        oncomplete={toggle}
        onday={view === "week" ? showDay : undefined}
      />
    </div>
  {/if}
  </CalendarContextMenu>
</Page>

{#snippet inspector()}
  {#if selection}{#key selection}<Inspector {selection} />{/key}{/if}
{/snippet}

<ScopeDialog />

{#snippet strip()}
  <WeekStrip value={calendar.anchor} {today} {weekStart} {marks} onselect={(d) => (calendar.anchor = d)} />
{/snippet}

{#if !wide.current}
  <Dialog bind:open={monthOpen} title="Choose a day" size="sm">
    <div class="flex justify-center">
      <Calendar
        value={calendar.anchor}
        {marks}
        onselect={(d) => {
          calendar.anchor = d;
          monthOpen = false;
        }}
      />
    </div>
  </Dialog>
{/if}
