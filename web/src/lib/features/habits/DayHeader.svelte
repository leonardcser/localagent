<script lang="ts">
import CalendarDays from "@lucide/svelte/icons/calendar-days";
import ChevronLeft from "@lucide/svelte/icons/chevron-left";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import { weekDays } from "#lib/domain/calendar.ts";
import { addDays, dayHeading, parseDay } from "#lib/domain/dates.ts";
import DayWon from "#lib/features/today/DayWon.svelte";
import LateNight from "#lib/features/today/LateNight.svelte";
import { clock } from "#lib/stores/clock.svelte.ts";
import IconButton from "#lib/ui/IconButton.svelte";

let {
  day,
  select,
  openCalendar,
}: {
  day: string;
  select: (day: string) => void;
  /** Offered when the month calendar isn't already on screen. */
  openCalendar?: () => void;
} = $props();
let today = $derived(clock.today);
let heading = $derived(dayHeading(day, today));
let relative = $derived(day >= addDays(today, -1));
let date = $derived(
  parseDay(day).toLocaleDateString("en-GB", {
    ...(!relative && { weekday: "short" }),
    day: "numeric",
    month: "short",
    ...(day.slice(0, 4) !== today.slice(0, 4) && { year: "numeric" }),
  }),
);
let lastWeek = $derived(weekDays(day, 1)[6] >= today);
</script>

<div class="flex h-ctl-md items-center gap-1">
  <h2 class="min-w-0 flex-1 truncate font-semibold" title={heading}>
    {#if relative}{heading}<span class="ml-1.5 font-normal text-fg-muted">{date}</span>
    {:else}<span class="max-sm:hidden">{heading}</span><span class="sm:hidden">{date}</span>{/if}
  </h2>
  <DayWon {day} />
  {#if day === today}<LateNight />{/if}
  {#if day !== today}<button type="button" class="h-ctl-md rounded-md px-2 text-sm font-medium text-habit hover:bg-hover" onclick={() => select(today)}>Today</button>{/if}
  {#if openCalendar}<IconButton icon={CalendarDays} label="Habit history" class="size-ctl-md" onclick={openCalendar} />{/if}
  <IconButton icon={ChevronLeft} label="Previous week" class="size-ctl-md" onclick={() => select(addDays(day, -7))} />
  <IconButton icon={ChevronRight} label="Next week" class="size-ctl-md" disabled={lastWeek} onclick={() => select(addDays(day, 7) > today ? today : addDays(day, 7))} />
</div>
