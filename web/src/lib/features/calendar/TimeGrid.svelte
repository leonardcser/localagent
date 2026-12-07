<script lang="ts">
import { onMount, type Snippet } from "svelte";
import {
  atMinutes,
  clamp,
  formatMinutes,
  MINUTES_PER_DAY,
  minutesOn,
  snap,
} from "#lib/domain/calendar.ts";
import { addDays, localDay, parseDay } from "#lib/domain/dates.ts";
import { cn } from "#lib/ui/cn.ts";
import { calendar, type Draft } from "./calendar.svelte.ts";
import ItemChip from "./ItemChip.svelte";
import {
  allDayByDay,
  type CalendarItem,
  interval,
  key,
  type Segment,
  segmentsByDay,
  TASK_MINUTES,
} from "./items.ts";

let {
  days,
  items,
  today,
  selected,
  draft,
  scroller,
  showHeader = true,
  dragging = $bindable(false),
  offset = 0,
  tracking = false,
  top,
  onselect,
  oncreate,
  onmoveblock,
  onmovetask,
  oncomplete,
  onday,
  onclear,
}: {
  days: string[];
  items: CalendarItem[];
  today: string;
  /** Key of the selected item. */
  selected?: string;
  /** The block or task being created, drawn as a ghost. */
  draft?: Draft;
  /** The scroll container, for auto-scroll while dragging. */
  scroller?: HTMLElement;
  showHeader?: boolean;
  /** True while an item is being dragged (the swipe gesture yields to it). */
  dragging?: boolean;
  /** Horizontal shift of the day columns during a swipe, in px. */
  offset?: number;
  /** The swipe follows the finger (no transition). */
  tracking?: boolean;
  /** Rendered at the top of the sticky head (the week strip on iPhone). */
  top?: Snippet;
  onselect: (item: CalendarItem) => void;
  oncreate: (draft: Draft) => void;
  onmoveblock: (id: string, start: number, end: number) => void;
  onmovetask: (id: string, day: string, minutes?: number) => void;
  oncomplete: (item: CalendarItem) => void;
  onday?: (day: string) => void;
  /** A click on empty space: close the editor. */
  onclear?: () => void;
} = $props();

const SNAP = 15;
const coarse =
  typeof matchMedia !== "undefined" && matchMedia("(pointer: coarse)").matches;
/** Height of one all-day row (a chip and its gap), for the resize handle. */
const ALL_DAY_ROW = coarse ? 25 : 23;

let bodyEl = $state<HTMLElement>();
let allDayEl = $state<HTMLElement>();
let headEl = $state<HTMLElement>();
let gutterEl = $state<HTMLElement>();

// --- Drag state -----------------------------------------------------------

type Mode = "move" | "resize" | "create";
type Preview =
  | { kind: "block"; key: string; start: number; end: number }
  | { kind: "task"; key: string; day: string; minutes?: number }
  | { kind: "create"; start: number; end: number };

interface Gesture {
  mode: Mode;
  item?: CalendarItem;
  pointerId: number;
  touch: boolean;
  x0: number;
  y0: number;
  x: number;
  y: number;
  /** Day index and raw minutes under the pointer at the start. */
  day0: number;
  min0: number | null;
  started: boolean;
  /** The pointer travelled; a new block needs a drag, not a click. */
  moved: boolean;
  /** Touch drags start after a long press. */
  armed: boolean;
  timer?: ReturnType<typeof setTimeout>;
}

let gesture: Gesture | null = null;
let preview = $state<Preview | null>(null);
let raf = 0;

/** Day index and wall-clock minutes under a point; minutes is null over the all-day row. */
function locate(x: number, y: number): { day: number; min: number | null } {
  const body = bodyEl?.getBoundingClientRect();
  if (!body) return { day: 0, min: 0 };
  const gutter = gutterEl?.offsetWidth ?? 0;
  const width = (body.width - gutter) / days.length;
  const day = clamp(
    Math.floor((x - body.left - gutter) / width),
    0,
    days.length - 1,
  );
  const allDay = allDayEl?.getBoundingClientRect();
  if (allDay && y < allDay.bottom) return { day, min: null };
  const min = clamp(
    ((y - body.top) / body.height) * MINUTES_PER_DAY,
    0,
    MINUTES_PER_DAY,
  );
  return { day, min };
}

function begin(e: PointerEvent, mode: Mode, item?: CalendarItem) {
  if (e.button !== 0 || gesture) return;
  if ((e.target as HTMLElement).closest("[role=checkbox]")) return;
  const touch = e.pointerType === "touch";
  // Touch: only items can be dragged (after a long press); empty space scrolls.
  if (!touch) e.preventDefault();
  const at = locate(e.clientX, e.clientY);
  gesture = {
    mode,
    item,
    pointerId: e.pointerId,
    touch,
    x0: e.clientX,
    y0: e.clientY,
    x: e.clientX,
    y: e.clientY,
    day0: at.day,
    min0: at.min,
    started: false,
    moved: false,
    armed: !touch,
  };
  // Touch: a long press arms the drag of an item or of a new block.
  if (touch && (item || mode === "create")) {
    gesture.timer = setTimeout(() => {
      if (!gesture) return;
      gesture.armed = true;
      start();
      navigator.vibrate?.(10);
    }, 350);
  }
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", end);
  window.addEventListener("pointercancel", cancel);
  window.addEventListener("keydown", escape, true);
}

/** Esc during a drag puts the item back. */
function escape(e: KeyboardEvent) {
  if (e.key !== "Escape" || !gesture?.started) return;
  e.preventDefault();
  e.stopPropagation();
  cancel();
}

function start() {
  if (!gesture || gesture.started) return;
  gesture.started = true;
  dragging = true;
  update();
  loop();
}

function move(e: PointerEvent) {
  const g = gesture;
  if (!g || e.pointerId !== g.pointerId) return;
  g.x = e.clientX;
  g.y = e.clientY;
  const far = Math.hypot(g.x - g.x0, g.y - g.y0) > (g.touch ? 8 : 3);
  if (far) g.moved = true;
  if (!g.started) {
    if (!far) return;
    // A touch that moves before the long press is a scroll or a swipe.
    if (!g.armed) return cancel();
    start();
  }
}

/** Recomputes the preview from the last pointer position (and after auto-scroll). */
function update() {
  const g = gesture;
  if (!g?.started) return;
  const at = locate(g.x, g.y);
  const day = days[at.day];
  const dayDelta = at.day - g.day0;

  let next: Preview | null = null;
  if (g.mode === "create") {
    const a = snap(g.min0 ?? 0, SNAP);
    const b = snap(at.min ?? 0, SNAP);
    const lo = Math.min(a, b);
    const hi = Math.max(a, b, lo + SNAP);
    const d = days[g.day0];
    next = { kind: "create", start: atMinutes(d, lo), end: atMinutes(d, hi) };
  } else if (g.item?.kind === "block") {
    const { start, end } = interval(g.item);
    if (g.mode === "resize") {
      const min = at.min ?? 0;
      const e2 = atMinutes(day, snap(min, SNAP));
      next = {
        kind: "block",
        key: key(g.item),
        start,
        end: Math.max(e2, start + SNAP * 60_000),
      };
    } else {
      const startDay = localDay(new Date(start));
      const startMin = minutesOn(start, startDay);
      const delta = (at.min ?? g.min0 ?? 0) - (g.min0 ?? 0);
      const s = atMinutes(
        addDays(startDay, dayDelta),
        snap(startMin + delta, SNAP),
      );
      next = {
        kind: "block",
        key: key(g.item),
        start: s,
        end: s + (end - start),
      };
    }
  } else if (g.item?.kind === "task") {
    const item = g.item;
    if (at.min === null) {
      next = { kind: "task", key: key(item), day, minutes: undefined };
    } else {
      // From the grid keep the grab offset; from the all-day row center on the pointer.
      const base =
        item.minutes !== undefined && g.min0 !== null
          ? item.minutes + at.min - g.min0
          : at.min - TASK_MINUTES / 2;
      const minutes = clamp(snap(base, SNAP), 0, MINUTES_PER_DAY - SNAP);
      const fromDay =
        item.minutes !== undefined ? addDays(item.day, dayDelta) : day;
      next = {
        kind: "task",
        key: key(item),
        day: days.includes(fromDay) ? fromDay : day,
        minutes,
      };
    }
  }
  if (next && !samePreview(next, preview)) preview = next;
}

function samePreview(a: Preview, b: Preview | null): boolean {
  if (!b || a.kind !== b.kind) return false;
  if (a.kind === "task" && b.kind === "task")
    return a.day === b.day && a.minutes === b.minutes;
  if (a.kind !== "task" && b.kind !== "task")
    return a.start === b.start && a.end === b.end;
  return false;
}

/** Per frame while dragging: auto-scroll near the edges, then refresh the preview. */
function loop() {
  cancelAnimationFrame(raf);
  const tick = () => {
    const g = gesture;
    if (!g?.started) return;
    if (scroller) {
      const r = scroller.getBoundingClientRect();
      // Scroll up only in a band under the sticky header: over the header
      // itself (the all-day row) the pointer moves all-day tasks.
      const head = headEl?.getBoundingClientRect().bottom ?? r.top;
      const top = head + 24;
      const edge = 40;
      const dy =
        g.y >= head && g.y < top
          ? -(top - g.y)
          : g.y > r.bottom - edge
            ? g.y - (r.bottom - edge)
            : 0;
      if (dy) scroller.scrollTop += clamp(dy / 3, -16, 16);
    }
    update();
    raf = requestAnimationFrame(tick);
  };
  raf = requestAnimationFrame(tick);
}

function finish() {
  const g = gesture;
  if (g?.timer) clearTimeout(g.timer);
  cancelAnimationFrame(raf);
  window.removeEventListener("pointermove", move);
  window.removeEventListener("pointerup", end);
  window.removeEventListener("pointercancel", cancel);
  window.removeEventListener("keydown", escape, true);
  gesture = null;
  dragging = false;
}

function cancel() {
  finish();
  preview = null;
}

function end(e: PointerEvent) {
  const g = gesture;
  if (!g || e.pointerId !== g.pointerId) return;
  const p = preview;
  finish();
  // A click selects an item; on empty space it only closes the editor, so a
  // stray click or tap never starts a new block.
  if (!g.started) {
    preview = null;
    if (g.item) onselect(g.item);
    else onclear?.();
    return;
  }
  // A long press lifted without a drag creates nothing either.
  if (p?.kind === "create" && !g.moved) {
    preview = null;
    return;
  }
  if (p?.kind === "create")
    oncreate({ type: "block", start: p.start, end: p.end });
  else if (p?.kind === "block" && g.item)
    onmoveblock(g.item.id, p.start, p.end);
  else if (p?.kind === "task" && g.item)
    onmovetask(g.item.id, p.day, p.minutes);
  // Keep the preview until the store reflects the change, so nothing jumps back.
  queueMicrotask(() => (preview = null));
}

// While a touch drag runs, the page must not scroll under the finger.
onMount(() => {
  const block = (e: TouchEvent) => {
    if (gesture?.started) e.preventDefault();
  };
  document.addEventListener("touchmove", block, { passive: false });
  return () => {
    document.removeEventListener("touchmove", block);
    finish();
  };
});

// --- Derived layout -------------------------------------------------------

let shown = $derived.by(() => {
  const p = preview;
  if (!p || p.kind === "create") return items;
  return items.map((item) => {
    if (key(item) !== p.key) return item;
    if (p.kind === "block" && item.kind === "block")
      return { ...item, start: p.start, end: p.end };
    if (p.kind === "task" && item.kind === "task")
      return { ...item, day: p.day, minutes: p.minutes };
    return item;
  });
});

let segments = $derived(segmentsByDay(shown, days));
let allDay = $derived(allDayByDay(shown));
let allDayRows = $derived(
  Math.max(0, ...days.map((d) => allDay.get(d)?.length ?? 0)),
);
// Rows shown: the remembered height, never more than the busiest day needs.
let allDayLimit = $derived(Math.min(calendar.allDayRows, allDayRows));

/** Dragging the bottom edge of the all-day section shows more or fewer rows. */
function resizeAllDay(e: PointerEvent) {
  if (allDayRows <= 1) return;
  e.preventDefault();
  const handle = e.currentTarget as HTMLElement;
  handle.setPointerCapture(e.pointerId);
  const startY = e.clientY;
  const start = Math.max(1, allDayLimit);
  const move = (ev: PointerEvent) => {
    const rows = start + Math.round((ev.clientY - startY) / ALL_DAY_ROW);
    calendar.allDayRows = Math.max(1, Math.min(allDayRows, rows));
  };
  const end = () => {
    handle.removeEventListener("pointermove", move);
    handle.removeEventListener("pointerup", end);
    handle.removeEventListener("pointercancel", end);
  };
  handle.addEventListener("pointermove", move);
  handle.addEventListener("pointerup", end);
  handle.addEventListener("pointercancel", end);
}
let ghost = $derived.by(() => {
  if (preview?.kind === "create")
    return { start: preview.start, end: preview.end };
  if (draft?.type === "block") return draft;
  return null;
});
let ghostDay = $derived(draft?.type === "task" ? draft.day : null);

let now = $state(new Date());
onMount(() => {
  const t = setInterval(() => (now = new Date()), 30_000);
  return () => clearInterval(t);
});
let nowMinutes = $derived(now.getHours() * 60 + now.getMinutes());

const hours = Array.from({ length: 23 }, (_, i) => i + 1);

function pct(min: number) {
  return `${(min / MINUTES_PER_DAY) * 100}%`;
}

function segmentStyle(s: Segment) {
  const height = Math.max(s.bottom - s.top, SNAP);
  // A cascaded item starts one indent further right and splits what is left.
  const indent = `${s.depth * 0.75}rem`;
  const share = `(100% - ${indent}) / ${s.cols}`;
  return `top:${pct(s.top)};height:calc(${pct(height)} - 1px);left:calc(${indent} + ${share} * ${s.col} + 1px);width:calc(${share} - 3px)`;
}

function weekday(day: string) {
  return parseDay(day).toLocaleDateString("en-GB", { weekday: "short" });
}

/** Scrolls to the working day, or to now when today is on screen. */
export function scrollToStart() {
  if (!scroller || !bodyEl) return;
  // Start on a whole hour with room above it, so its label is not clipped.
  const target = days.includes(today)
    ? Math.max(0, Math.floor(nowMinutes / 60) * 60 - 120)
    : 7 * 60;
  const body = bodyEl.getBoundingClientRect();
  const sc = scroller.getBoundingClientRect();
  const head = headEl?.offsetHeight ?? 0;
  scroller.scrollTop =
    body.top -
    sc.top +
    scroller.scrollTop +
    (target / MINUTES_PER_DAY) * body.height -
    head -
    12;
}

let cols = $derived(
  `grid-template-columns: var(--cal-gutter) repeat(${days.length}, minmax(0, 1fr))`,
);
</script>

<div class="flex flex-col overflow-x-clip [--cal-gutter:3.5rem] [--hour:3rem] touch:[--cal-gutter:3.25rem] touch:[--hour:3.5rem]">
  <!-- Sticky head: day names and the all-day row share the body's columns. -->
  <div bind:this={headEl} class="sticky top-0 z-20 bg-bg">
    {#if top}{@render top()}{/if}
    {#if showHeader}
      <div class="grid border-b border-border" style={cols}>
        <div></div>
        {#each days as day (day)}
          {@const isToday = day === today}
          <button
            type="button"
            class="flex h-ctl-md min-w-0 items-center justify-center gap-1.5 text-sm text-fg-muted disabled:cursor-default enabled:hover:text-fg"
            disabled={!onday}
            onclick={() => onday?.(day)}
          >
            <span>{weekday(day)}</span>
            <span
              class={cn(
                "flex h-5.5 min-w-5.5 items-center justify-center rounded-full px-1 font-semibold tabular-nums",
                isToday ? "bg-accent text-accent-fg" : "text-fg",
              )}>{parseDay(day).getDate()}</span
            >
          </button>
        {/each}
      </div>
    {/if}
    <div bind:this={allDayEl} class="group/allday relative grid border-b border-border" style={cols}>
      <div class="flex items-start justify-end pt-1.5 pr-2 text-xs text-fg-subtle">All day</div>
      {#each days as day (day)}
        {@const list = allDay.get(day) ?? []}
        {@const limit = list.length <= allDayLimit ? list.length : Math.max(0, allDayLimit - 1)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div
          role="presentation"
          class="flex min-h-7 min-w-0 flex-col gap-px border-l border-border p-0.5 transition-transform duration-200 ease-out"
          style:transform={offset ? `translateX(${offset}px)` : undefined}
          style:transition={tracking ? "none" : undefined}
          onclick={(e) => {
            if (e.target === e.currentTarget) oncreate({ type: "task", day });
          }}
        >
          {#each list.slice(0, limit) as item (key(item))}
            <ItemChip
              {item}
              selected={selected === key(item)}
              onpointerdown={(e) => begin(e, "move", item)}
              onkeyselect={() => onselect(item)}
              {oncomplete}
            />
          {/each}
          {#if limit < list.length}
            <button
              type="button"
              class="h-5.5 rounded-sm px-1.5 text-left text-xs text-fg-muted hover:bg-hover touch:h-6"
              onclick={() => (calendar.allDayRows = allDayRows)}
            >
              {list.length - limit} more
            </button>
          {/if}
          {#if ghostDay === day}
            <div class="flex h-5.5 items-center rounded-sm bg-selected px-1.5 text-sm text-fg-muted shadow-[inset_0_0_0_1px_var(--color-accent)] touch:h-6">
              New task
            </div>
          {/if}
        </div>
      {/each}
      {#if allDayRows > 1}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          class="absolute inset-x-0 -bottom-1 z-10 flex h-2 cursor-row-resize touch-none justify-center"
          title="Drag to show more or fewer all-day tasks"
          onpointerdown={resizeAllDay}
        >
          <span class="mt-0.5 h-1 w-8 rounded-full bg-border-strong opacity-0 transition-opacity group-hover/allday:opacity-100 touch:opacity-100"></span>
        </div>
      {/if}
    </div>
  </div>

  <!-- Hour grid -->
  <div bind:this={bodyEl} class="relative grid h-[calc(var(--hour)*24)] select-none" style={cols}>
    <div bind:this={gutterEl} class="relative" aria-hidden="true">
      {#each hours as h (h)}
        <span
          class="absolute right-2 -translate-y-1/2 text-xs tabular-nums text-fg-subtle"
          style:top={pct(h * 60)}>{String(h).padStart(2, "0")}:00</span
        >
      {/each}
    </div>
    {#each days as day (day)}
      {@const isToday = day === today}
      <div
        role="presentation"
        class="relative min-w-0 border-l border-border transition-transform duration-200 ease-out bg-[linear-gradient(var(--color-border)_1px,transparent_1px)] bg-size-[100%_var(--hour)] bg-position-[0_-1px]"
        style:transform={offset ? `translateX(${offset}px)` : undefined}
          style:transition={tracking ? "none" : undefined}
        onpointerdown={(e) => {
          if (e.target === e.currentTarget) begin(e, "create");
        }}
      >
        {#each segments.get(day) ?? [] as s (key(s.item))}
          <ItemChip
            item={s.item}
            segment={s}
            style={segmentStyle(s)}
            selected={selected === key(s.item)}
            lifted={preview !== null && preview.kind !== "create" && preview.key === key(s.item)}
            onpointerdown={(e) => begin(e, "move", s.item)}
            onresize={s.item.kind === "block" && !s.clippedEnd && !coarse
              ? (e) => begin(e, "resize", s.item)
              : undefined}
            onkeyselect={() => onselect(s.item)}
            {oncomplete}
          />
        {/each}

        {#if ghost && ghost.start < atMinutes(day, MINUTES_PER_DAY) && ghost.end > atMinutes(day, 0)}
          {@const top = minutesOn(ghost.start, day)}
          {@const bottom = minutesOn(ghost.end, day)}
          <div
            class="pointer-events-none absolute right-0.5 left-px z-10 flex flex-col overflow-hidden rounded-sm bg-selected px-1.5 py-1 text-sm shadow-[inset_0_0_0_1px_var(--color-accent)]"
            style:top={pct(top)}
            style:height="calc({pct(bottom - top)} - 1px)"
          >
            <span class="font-medium text-fg">New block</span>
            <span class="text-xs tabular-nums text-fg-muted"
              >{formatMinutes(minutesOn(ghost.start, day))} – {formatMinutes(minutesOn(ghost.end, day))}</span
            >
          </div>
        {/if}

        {#if isToday}
          <div
            class="pointer-events-none absolute inset-x-0 z-10 h-0.5 -translate-y-1/2 bg-accent"
            style:top={pct(nowMinutes)}
          >
            <span class="absolute top-1/2 -left-1 size-2 -translate-y-1/2 rounded-full bg-accent"></span>
          </div>
        {/if}
      </div>
    {/each}
  </div>
</div>
