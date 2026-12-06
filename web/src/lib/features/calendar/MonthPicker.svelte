<script lang="ts">
import { untrack } from "svelte";
import ChevronLeft from "@lucide/svelte/icons/chevron-left";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import { monthGrid, periodTitle, type Weekday } from "#lib/domain/calendar.ts";
import { addMonths, parseDay } from "#lib/domain/dates.ts";
import { cn } from "#lib/ui/cn.ts";
import IconButton from "#lib/ui/IconButton.svelte";

let {
  value,
  today,
  weekStart,
  marks,
  onselect,
}: {
  /** The selected day. */
  value: string;
  today: string;
  weekStart: Weekday;
  /** Days that get a dot (days with something on them). */
  marks: ReadonlySet<string>;
  onselect: (day: string) => void;
} = $props();

// The sheet opens on the selected day's month, then pages freely.
let month = $state(untrack(() => value.slice(0, 7)));
let weeks = $derived(monthGrid(`${month}-01`, weekStart));
let weekdays = $derived(
  weeks[0].map((d) =>
    parseDay(d).toLocaleDateString("en-GB", { weekday: "narrow" }),
  ),
);

function step(n: number) {
  month = addMonths(`${month}-01`, n).slice(0, 7);
}
</script>

<!-- A compact month for jumping to a day on iPhone. -->
<div class="flex flex-col gap-2 px-4 pt-2 pb-4">
  <div class="flex items-center gap-1">
    <h3 class="flex-1 text-base font-semibold">{periodTitle("month", `${month}-01`, weekStart)}</h3>
    <IconButton icon={ChevronLeft} label="Previous month" onclick={() => step(-1)} />
    <IconButton icon={ChevronRight} label="Next month" onclick={() => step(1)} />
  </div>
  <div class="grid grid-cols-7 text-center text-xs text-fg-subtle">
    {#each weekdays as d, i (i)}<span class="py-1">{d}</span>{/each}
  </div>
  <div class="grid grid-cols-7 gap-y-1">
    {#each weeks.flat() as day (day)}
      {@const isSel = day === value}
      {@const isToday = day === today}
      {@const inMonth = day.slice(0, 7) === month}
      <button
        type="button"
        aria-label={parseDay(day).toDateString()}
        aria-pressed={isSel}
        class="flex h-ctl-md flex-col items-center justify-center"
        onclick={() => onselect(day)}
      >
        <span
          class={cn(
            "flex size-8 items-center justify-center rounded-full text-base tabular-nums",
            isSel ? (isToday ? "bg-accent font-semibold text-accent-fg" : "bg-fg font-semibold text-bg") : isToday ? "font-semibold text-accent" : inMonth ? "text-fg" : "text-fg-subtle",
          )}>{parseDay(day).getDate()}</span
        >
        <span class={cn("mt-0.5 size-1 rounded-full", marks.has(day) && !isSel ? "bg-fg-subtle" : "bg-transparent")}></span>
      </button>
    {/each}
  </div>
</div>
