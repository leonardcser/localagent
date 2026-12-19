<script lang="ts">
import { onMount } from "svelte";
import {
  atMinutes,
  clamp,
  formatMinutes,
  minutesOn,
} from "#lib/domain/calendar.ts";
import { addDays, daysBetween, localDay, parseDay } from "#lib/domain/dates.ts";
import { cn } from "#lib/ui/cn.ts";
import { dismissFirst } from "#lib/ui/dismissFirst.ts";
import type { CalendarDraft, Slot, Span } from "./draft.svelte.ts";
import ItemChip from "./ItemChip.svelte";
import {
  type CalendarItem,
  type EntryItem,
  isTimed,
  interval,
  itemsOnDay,
  key,
} from "./items.ts";

let {
  weeks,
  month,
  items,
  today,
  selected,
  draft,
  onselect,
  oncreate,
  onmoveentry,
  onmovetask,
  oncomplete,
  onday,
}: {
  weeks: string[][];
  /** "YYYY-MM" of the month on screen; other days are muted. */
  month: string;
  items: CalendarItem[];
  today: string;
  selected?: string;
  draft?: CalendarDraft;
  onselect: (item: CalendarItem) => void;
  oncreate: (slot: Slot) => void;
  onmoveentry: (item: EntryItem, to: Span) => void;
  onmovetask: (id: string, day: string, minutes?: number) => void;
  oncomplete: (item: CalendarItem) => void;
  onday: (day: string) => void;
} = $props();

const CHIP = 22;
const HEAD = 28;

let gridEl = $state<HTMLElement>();
let capacity = $state(3);

onMount(() => {
  if (!gridEl) return;
  const ro = new ResizeObserver(() => {
    const cell = gridEl?.querySelector<HTMLElement>("[data-cell]");
    if (cell)
      capacity = Math.max(1, Math.floor((cell.clientHeight - HEAD - 4) / CHIP));
  });
  ro.observe(gridEl);
  return () => ro.disconnect();
});

// --- Drag: move an item to another day, keeping its time ------------------

let drag: {
  item: CalendarItem;
  from: string;
  x0: number;
  y0: number;
  touch: boolean;
  started: boolean;
  pointerId: number;
} | null = null;
let target = $state<string | null>(null);
let dragKey = $state<string | null>(null);

function dayAt(x: number, y: number): string {
  const r = gridEl?.getBoundingClientRect();
  if (!r) return weeks[0][0];
  const col = clamp(Math.floor(((x - r.left) / r.width) * 7), 0, 6);
  const row = clamp(
    Math.floor(((y - r.top) / r.height) * weeks.length),
    0,
    weeks.length - 1,
  );
  return weeks[row][col];
}

function begin(e: PointerEvent, item: CalendarItem, day: string) {
  // Ctrl-click is a right click on a Mac.
  if (e.button !== 0 || e.ctrlKey || e.defaultPrevented || drag) return;
  if ((e.target as HTMLElement).closest("[role=checkbox]")) return;
  // Touch only taps to select; moving to another day happens in the editor.
  // Items of read-only calendars only open.
  const touch =
    e.pointerType === "touch" || (item.kind === "entry" && !item.editable);
  if (!touch) e.preventDefault();
  drag = {
    item,
    from: day,
    x0: e.clientX,
    y0: e.clientY,
    touch,
    started: false,
    pointerId: e.pointerId,
  };
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", end);
  window.addEventListener("pointercancel", stop);
  window.addEventListener("keydown", escape, true);
}

/** Esc during a drag leaves the item where it was. */
function escape(e: KeyboardEvent) {
  if (e.key !== "Escape" || !drag?.started) return;
  e.preventDefault();
  e.stopPropagation();
  stop();
}

function move(e: PointerEvent) {
  if (!drag || e.pointerId !== drag.pointerId || drag.touch) return;
  if (!drag.started && Math.hypot(e.clientX - drag.x0, e.clientY - drag.y0) < 3)
    return;
  drag.started = true;
  dragKey = key(drag.item);
  const day = dayAt(e.clientX, e.clientY);
  if (day !== target) target = day;
}

function stop() {
  window.removeEventListener("pointermove", move);
  window.removeEventListener("pointerup", end);
  window.removeEventListener("pointercancel", stop);
  window.removeEventListener("keydown", escape, true);
  drag = null;
  target = null;
  dragKey = null;
}

function end(e: PointerEvent) {
  const d = drag;
  const to = target;
  stop();
  if (!d) return;
  if (!d.started || !to) {
    if (Math.hypot(e.clientX - d.x0, e.clientY - d.y0) < 8) onselect(d.item);
    return;
  }
  const delta = daysBetween(d.from, to);
  if (!delta) return;
  if (d.item.kind === "entry" && d.item.allDay) {
    const { startOn = "", endOn = "" } = d.item.occurrence;
    onmoveentry(d.item, {
      startOn: addDays(startOn, delta),
      endOn: addDays(endOn, delta),
    });
  } else if (d.item.kind === "entry") {
    const { start, end } = interval(d.item);
    const startDay = localDay(new Date(start));
    const s = atMinutes(addDays(startDay, delta), minutesOn(start, startDay));
    onmoveentry(d.item, { startAt: s, endAt: s + (end - start) });
  } else {
    onmovetask(d.item.id, addDays(d.item.day, delta), d.item.minutes);
  }
}

onMount(() => stop);

let byDay = $derived.by(() => {
  const map = new Map<string, CalendarItem[]>();
  for (const day of weeks.flat()) map.set(day, itemsOnDay(items, day));
  return map;
});

function timeOn(item: CalendarItem, day: string): string | undefined {
  if (!isTimed(item)) return undefined;
  return formatMinutes(minutesOn(interval(item).start, day));
}

let weekdays = $derived(
  weeks[0].map((d) =>
    parseDay(d).toLocaleDateString("en-GB", { weekday: "short" }),
  ),
);
</script>

<div {@attach dismissFirst} class="flex min-h-0 flex-1 flex-col">
  <div class="grid shrink-0 grid-cols-7 border-b border-border">
    {#each weekdays as name (name)}
      <div class="flex h-ctl-md items-center px-2 text-sm text-fg-muted">{name}</div>
    {/each}
  </div>
  <div
    bind:this={gridEl}
    class="grid min-h-0 flex-1 grid-cols-7 select-none"
    style:grid-template-rows="repeat({weeks.length}, minmax(6rem, 1fr))"
  >
    {#each weeks as week, w (week[0])}
      {#each week as day, i (day)}
        {@const list = byDay.get(day) ?? []}
        {@const shown = list.length > capacity ? capacity - 1 : list.length}
        {@const inMonth = day.slice(0, 7) === month}
        {@const isToday = day === today}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div
          data-cell
          role="presentation"
          class={cn(
            "flex min-h-0 min-w-0 flex-col gap-px overflow-hidden px-1 pb-1",
            i > 0 && "border-l border-border",
            w > 0 && "border-t border-border",
            target === day && "bg-selected",
          )}
          onclick={(e) => {
            if (e.target === e.currentTarget) oncreate({ day });
          }}
        >
          <div class="flex h-7 shrink-0 items-center">
            <button
              type="button"
              aria-label="Show {day}"
              class={cn(
                "flex h-5.5 min-w-5.5 items-center justify-center rounded-full px-1 text-sm font-semibold tabular-nums hover:bg-hover",
                isToday ? "bg-accent text-accent-fg hover:bg-accent" : inMonth ? "text-fg" : "text-fg-subtle",
              )}
              onclick={() => onday(day)}
            >{parseDay(day).getDate()}</button>
          </div>
          {#each list.slice(0, shown) as item (key(item))}
            <ItemChip
              {item}
              time={timeOn(item, day)}
              selected={selected === key(item)}
              lifted={dragKey === key(item)}
              onpointerdown={(e) => begin(e, item, day)}
              onkeyselect={() => onselect(item)}
              {oncomplete}
            />
          {/each}
          {#if shown < list.length}
            <button
              type="button"
              class="h-5.5 shrink-0 rounded-sm px-1.5 text-left text-xs text-fg-muted hover:bg-hover"
              onclick={() => onday(day)}>{list.length - shown} more</button
            >
          {/if}
          {#if draft?.day === day}
            <div data-active class="h-5.5 shrink-0 truncate rounded-sm bg-selected px-1.5 text-sm text-fg-muted shadow-[inset_0_0_0_1px_var(--color-accent)]">
              {draft.label}
            </div>
          {/if}
        </div>
      {/each}
    {/each}
  </div>
</div>
