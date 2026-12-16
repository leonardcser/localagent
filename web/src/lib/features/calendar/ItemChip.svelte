<script lang="ts">
import { formatMinutes } from "#lib/domain/calendar.ts";
import {
  FLAG_HUE,
  fillColor,
  markColor,
  tagsHue,
} from "#lib/features/areas/areaColor.ts";
import { lookHue, lookIcon } from "#lib/features/icons/icons.ts";
import { calendars } from "#lib/stores/calendars.svelte.ts";
import Checkbox from "#lib/ui/Checkbox.svelte";
import { cn } from "#lib/ui/cn.ts";
import { calendarHue } from "./calendarColor.ts";
import type { CalendarItem, Segment } from "./items.ts";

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

let isBlock = $derived(item.kind === "entry");
let entry = $derived(item.kind === "entry" ? item.entry : undefined);
let event = $derived(!!entry?.title);
// Keep high priority and area colors ahead of the default block color.
let high = $derived(item.task?.priority === "high");
let habit = $derived(item.kind === "entry" ? item.habit : undefined);
let project = $derived(item.kind === "entry" ? item.project : undefined);
let look = $derived(habit ?? project);
let hue = $derived(
  entry?.title
    ? calendarHue(calendars.byId.get(entry.calendarId))
    : high
      ? FLAG_HUE
      : look
        ? lookHue(look)
        : isBlock && !item.task?.tagIds.length
          ? 77
          : tagsHue(item.task?.tagIds),
);
let minutes = $derived(segment ? segment.bottom - segment.top : 0);
let start = $derived(segment ? formatMinutes(segment.top) : (time ?? ""));
let end = $derived(
  segment && item.kind === "entry" ? formatMinutes(segment.bottom) : "",
);
let timeLabel = $derived(end ? `${start} – ${end}` : start);
let label = $derived(
  `${event ? "Event" : habit ? "Habit" : project ? "Project" : isBlock ? "Time block" : "Task"}: ${item.title}${timeLabel ? `, ${timeLabel}` : ""}`,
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
  data-item
  class={cn(
    "@container group flex min-w-0 cursor-default overflow-hidden rounded-sm text-sm outline-offset-1 [-webkit-touch-callout:none]",
    segment ? "absolute z-[1] touch-manipulation" : "h-5.5 shrink-0 items-center gap-1.5 px-1.5 touch:h-6",
    isBlock
      ? selected
        ? "bg-(--tint) text-accent-fg"
        : "bg-(--fill) text-fg"
      : high
        ? cn("bg-(--fill) text-fg", selected && "shadow-[inset_0_0_0_1px_var(--color-accent)]")
        : selected
          ? "bg-[color-mix(in_oklab,var(--color-fg)_14%,var(--color-bg))] text-fg shadow-[inset_0_0_0_1px_var(--color-accent)]"
          : "bg-[color-mix(in_oklab,var(--color-fg)_8%,var(--color-bg))] text-fg hover:bg-[color-mix(in_oklab,var(--color-fg)_12%,var(--color-bg))]",
    segment && (minutes >= 40 ? "flex-col px-1.5 py-1" : "items-center gap-1.5 px-1.5"),
    event && !selected && "shadow-[inset_3px_0_var(--tint)] bg-[color-mix(in_oklab,var(--tint)_22%,var(--color-bg))]",
    entry?.status === "tentative" && !selected && "opacity-70",
    segment?.depth && "ring-1 ring-bg",
    lifted && "z-30 opacity-90 shadow-float",
  )}
  style="--tint: {markColor(hue)}; --fill: {fillColor(hue)};{style ?? ''}"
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
    <span class={cn("hidden shrink-0 text-xs tabular-nums @[7rem]:inline", selected && isBlock ? "text-accent-fg/80" : "text-fg-muted")}>{time}</span>
  {/if}
  <span
    class={cn(
      "min-w-0 truncate font-medium",
      segment && minutes >= 40 && "shrink-0",
      item.done && "text-fg-subtle line-through",
      selected && isBlock && "text-accent-fg",
    )}>
    {#if look}
      {@const Icon = lookIcon(look.icon)}
      <Icon class="mr-1 inline size-3.5 align-[-0.125em] {selected ? '' : 'text-(--tint)'}" />
    {/if}{item.title}
  </span>
  {#if segment}
    <!-- Narrow chips drop the end time instead of cutting the range. -->
    <span
      class={cn(
        "text-xs whitespace-nowrap tabular-nums",
        selected && isBlock ? "text-accent-fg/80" : "text-fg-muted",
        minutes < 40 && "ml-auto hidden shrink-0 @[8rem]:inline",
      )}
      >{start}{#if end}<span class={minutes < 40 ? "hidden @[13rem]:inline" : "hidden @[6rem]:inline"}>{` – ${end}`}</span>{/if}</span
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
