<script lang="ts">
import { formatMinutes } from "#lib/domain/calendar.ts";
import {
  fillColor,
  markColor,
  solidColor,
} from "#lib/features/areas/areaColor.ts";
import Checkbox from "#lib/ui/Checkbox.svelte";
import { cn } from "#lib/ui/cn.ts";
import { calendar } from "./calendar.svelte.ts";
import { itemHue } from "./calendarColor.ts";
import { itemLook, type Surface } from "./itemLook.ts";
import { type CalendarItem, key, type Segment } from "./items.ts";

/** The more fixed an item is, the more solid it looks. `--muted` is its time. */
const surfaces: Record<Surface, string> = {
  event: "bg-(--solid) text-accent-fg [--muted:var(--color-accent-fg)]",
  tentative:
    "bg-[repeating-linear-gradient(-45deg,var(--fill)_0_6px,color-mix(in_oklab,var(--fill),var(--color-bg)_45%)_6px_12px)] text-fg",
  block: "bg-(--fill) text-fg",
  task: "bg-bg text-fg shadow-[inset_0_0_0_1px_color-mix(in_oklab,var(--tint)_45%,var(--color-bg))]",
  done: "bg-[color-mix(in_oklab,var(--color-fg)_6%,var(--color-bg))] text-fg-subtle [--muted:var(--color-fg-subtle)]",
};
/** A ring with a gap inside, so it shows on a solid event of any color. */
const selectedRing =
  "shadow-[inset_0_0_0_2px_var(--color-accent),inset_0_0_0_3px_var(--color-bg)]";

let {
  item,
  segment,
  style,
  time,
  selected = false,
  lifted = false,
  onpointerdown,
  onresize,
  onkeyselect,
  oncomplete,
}: {
  item: CalendarItem;
  /** On the hour grid: the piece of the item on this day. Absent in rows. */
  segment?: Segment;
  style?: string;
  /** In rows: a start time shown before the title. */
  time?: string;
  selected?: boolean;
  /** Being dragged. */
  lifted?: boolean;
  onpointerdown: (e: PointerEvent) => void;
  onresize?: (e: PointerEvent) => void;
  onkeyselect: () => void;
  oncomplete: (item: CalendarItem) => void;
} = $props();

let look = $derived(itemLook(item));
let hue = $derived(itemHue(item, calendar.coloring));
let colors = $derived(
  hue === undefined
    ? "--tint: var(--color-fg-muted); --fill: color-mix(in oklab, var(--color-fg) 12%, var(--color-bg));"
    : `--tint: ${markColor(hue)}; --fill: ${fillColor(hue)}; --solid: ${solidColor(hue)};`,
);
let minutes = $derived(segment ? segment.bottom - segment.top : 0);
/** On the hour grid with room for the time under the title. */
let tall = $derived(minutes >= 40);
let start = $derived(segment ? formatMinutes(segment.top) : (time ?? ""));
let end = $derived(
  segment && item.kind === "entry" ? formatMinutes(segment.bottom) : "",
);
let timeLabel = $derived(end ? `${start} – ${end}` : start);
let label = $derived(
  `${look.name}: ${item.title}${timeLabel ? `, ${timeLabel}` : ""}`,
);

function onkeydown(e: KeyboardEvent) {
  if (e.key === "Enter" || e.key === " ") {
    e.preventDefault();
    onkeyselect();
  }
}
</script>

<div
  role="button"
  tabindex="0"
  aria-label={label}
  aria-pressed={selected}
  data-item={key(item)}
  data-active={selected || undefined}
  class={cn(
    "@container group flex min-w-0 cursor-default [--muted:var(--color-fg-muted)] overflow-hidden rounded-sm px-1.5 text-sm outline-offset-1 [-webkit-touch-callout:none]",
    segment ? "absolute z-[1] touch-manipulation" : "h-5.5 shrink-0 touch:h-6",
    tall ? "flex-col py-1" : "items-center gap-1.5",
    surfaces[look.surface],
    segment?.depth && "ring-1 ring-bg",
    selected && selectedRing,
    lifted && "z-30 opacity-90 shadow-float",
  )}
  style="{colors}{style ?? ''}"
  {onpointerdown}
  {onkeydown}
>
  {#if item.kind === "task"}
    <Checkbox
      checked={item.done}
      label="Complete {item.title}"
      class={cn("size-3.5 touch:size-4", !item.done && "shadow-[inset_0_0_0_1.5px_var(--tint)] hover:text-(--tint)")}
      onchange={() => oncomplete(item)}
    />
  {/if}
  {#if !segment && time}
    <span class="hidden shrink-0 text-xs text-(--muted) tabular-nums @[7rem]:inline">{time}</span>
  {/if}
  <span class={cn("min-w-0 truncate font-medium", tall && "shrink-0", item.done && "line-through")}>
    {#if look.icon}<look.icon class="mr-1 inline size-3.5 align-[-0.125em] text-(--tint)" />{/if}{item.title}
  </span>
  {#if segment}
    <!-- Narrow chips drop the end time instead of cutting the range. -->
    <span class={cn("text-xs whitespace-nowrap text-(--muted) tabular-nums", !tall && "ml-auto hidden shrink-0 @[8rem]:inline")}
      >{start}{#if end}<span class={tall ? "hidden @[6rem]:inline" : "hidden @[13rem]:inline"}>{` – ${end}`}</span>{/if}</span
    >
  {/if}
  {#if onresize}
    <span
      aria-hidden="true"
      class="absolute inset-x-0 bottom-0 h-1.5 cursor-ns-resize"
      onpointerdown={(e) => {
        e.stopPropagation();
        onresize(e);
      }}
    ></span>
  {/if}
</div>
