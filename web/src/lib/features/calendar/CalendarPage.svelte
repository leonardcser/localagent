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
  viewDays,
} from "#lib/domain/calendar.ts";
import { weekStartsOn } from "#lib/domain/dates.ts";
import { areasOf, matchesFilter } from "#lib/domain/taskView.ts";
import { palette } from "#lib/features/shell/palette.svelte.ts";
import { taskUi } from "#lib/features/tasks/taskUi.svelte.ts";
import ViewMenu from "#lib/features/tasks/ViewMenu.svelte";
import { loadView, saveView } from "#lib/features/tasks/viewStore.ts";
import { blocks } from "#lib/stores/blocks.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Calendar from "#lib/ui/Calendar.svelte";
import Dialog from "#lib/ui/Dialog.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import Page from "#lib/ui/Page.svelte";
import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
import Toolbar from "#lib/ui/Toolbar.svelte";
import { calendar, removeBlock } from "./calendar.svelte.ts";
import Inspector from "./Inspector.svelte";
import { buildItems, type CalendarItem, itemKey } from "./items.ts";
import MonthGrid from "./MonthGrid.svelte";
import TimeGrid from "./TimeGrid.svelte";
import WeekStrip from "./WeekStrip.svelte";

const locale = typeof navigator === "undefined" ? "en-GB" : navigator.language;
const weekStart = weekStartsOn(locale);
const wide = new MediaQuery("min-width: 900px", true);

const views: { value: CalendarView; label: string }[] = [
  { value: "day", label: "Day" },
  { value: "week", label: "Week" },
  { value: "month", label: "Month" },
];

// iPhone always shows one day; the desktop remembers its view.
let view = $derived<CalendarView>(wide.current ? calendar.view : "day");
let today = $derived(tasks.today);
let options = $state(loadView("calendar"));
$effect(() => {
  saveView("calendar", options);
});
let areas = $derived(areasOf(tasks.all));
// A block shows when its task passes the filter.
let items = $derived(
  buildItems(
    tasks.all.filter((t) => matchesFilter(t, options)),
    blocks.all,
  ),
);
let days = $derived(
  view === "month" ? [] : viewDays(view, calendar.anchor, weekStart),
);
let weeks = $derived(
  view === "month" ? monthGrid(calendar.anchor, weekStart) : [],
);
let title = $derived(
  periodTitle(wide.current ? view : "month", calendar.anchor, weekStart),
);

let selection = $derived(calendar.selection);
let selectedKey = $derived(
  selection?.kind === "block"
    ? itemKey("block", selection.id)
    : taskUi.openId
      ? itemKey("task", taskUi.openId)
      : undefined,
);
let draft = $derived(selection?.kind === "draft" ? selection.draft : undefined);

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
  void tasks.update(id, {
    due: minutes === undefined ? day : `${day}T${formatMinutes(minutes)}`,
  });
}

function toggle(item: CalendarItem) {
  if (item.kind !== "task") return;
  if (item.done) void tasks.update(item.id, { status: "todo" });
  else void tasks.complete(item.id);
}

/** New block at the next half hour of the day on screen (the iPhone + button). */
function newBlock() {
  const now = new Date();
  const next =
    Math.ceil((now.getHours() * 60 + now.getMinutes() + 1) / 30) * 30;
  const start = calendar.anchor === today ? Math.min(next, 23 * 60) : 9 * 60;
  calendar.draft({
    type: "block",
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
  if (!tasks.loaded || !blocks.loaded) return;
  scrolledFor = k;
  void tick().then(() => grid?.scrollToStart());
});
$effect(() => {
  if (view === "month") scrolledFor = "";
});

// "n" (new task) drafts a task on the day on screen.
const draftTask = () => calendar.draft({ type: "task", day: calendar.anchor });

onMount(() => {
  void blocks.load();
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
        if (sel?.kind !== "block") return;
        const b = blocks.all.find((x) => x.id === sel.id);
        if (b) void removeBlock(b);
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

function sheetTitle(): string {
  if (!selection) return "";
  if (selection.kind === "draft")
    return selection.draft.type === "block" ? "New block" : "New task";
  return "Time block";
}
</script>

<div class="flex h-full min-h-0">
  <div class="min-w-0 flex-1">
    <Page {title} width="full" flush bind:scrollEl class="pb-0">
      {#snippet actions()}
        {#if wide.current}
          <Toolbar label="Calendar">
            <ViewMenu bind:value={options} {areas} sorts={false} />
            <SegmentedControl label="View" options={views} bind:value={() => view, setView} class="mr-2 w-52" />
            <IconButton icon={ChevronLeft} variant="secondary" label="Previous {view}" shortcut="left" onclick={() => go(-1)} />
            <Button onclick={goToday}>Today</Button>
            <IconButton icon={ChevronRight} variant="secondary" label="Next {view}" shortcut="right" onclick={() => go(1)} />
          </Toolbar>
        {:else}
          <Toolbar label="Calendar">
            <Button onclick={goToday} class="mr-1">Today</Button>
            <ViewMenu bind:value={options} {areas} sorts={false} />
            <IconButton icon={CalendarIcon} label="Choose a day" onclick={() => (monthOpen = true)} />
            <IconButton icon={Plus} label="New block" onclick={newBlock} />
          </Toolbar>
        {/if}
      {/snippet}

      {#if view === "month"}
        <MonthGrid
          {weeks}
          month={calendar.anchor.slice(0, 7)}
          {items}
          {today}
          selected={selectedKey}
          {draft}
          onselect={(item) => calendar.select(item.kind, item.id)}
          oncreate={(d) => calendar.draft(d)}
          onmoveblock={(id, s, e) => blocks.update(id, { startAtMs: s, endAtMs: e })}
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
            {today}
            selected={selectedKey}
            {draft}
            scroller={scrollEl}
            showHeader={wide.current && view === "week"}
            {offset}
            {tracking}
            top={wide.current ? undefined : strip}
            onselect={(item) => calendar.select(item.kind, item.id)}
            oncreate={(d) => calendar.draft(d)}
            onmoveblock={(id, s, e) => blocks.update(id, { startAtMs: s, endAtMs: e })}
            onmovetask={moveTask}
            oncomplete={toggle}
            onday={view === "week" ? showDay : undefined}
            onclear={() => calendar.close()}
          />
        </div>
      {/if}
    </Page>
  </div>

  {#if wide.current && selection}
    <aside class="flex w-90 shrink-0 flex-col border-l border-border bg-bg" aria-label="Details">
      <Inspector {selection} />
    </aside>
  {/if}
</div>

{#snippet strip()}
  <WeekStrip value={calendar.anchor} {today} {weekStart} {marks} onselect={(d) => (calendar.anchor = d)} />
{/snippet}

{#if !wide.current}
  <Dialog
    bind:open={() => !!selection, (open) => !open && calendar.close()}
    title={sheetTitle()}
    hideTitle
  >
    {#if selection}<Inspector {selection} />{/if}
  </Dialog>
  <Dialog bind:open={monthOpen} title="Choose a day" hideTitle>
    <div class="flex justify-center px-4 pt-2 pb-4">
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
