<script lang="ts">
import { weekDays, type Weekday } from "#lib/domain/calendar.ts";
import { parseDay } from "#lib/domain/dates.ts";
import { cn } from "#lib/ui/cn.ts";

let {
  value,
  today,
  weekStart,
  marks,
  onselect,
}: {
  value: string;
  today: string;
  weekStart: Weekday;
  marks: ReadonlySet<string>;
  onselect: (day: string) => void;
} = $props();

let days = $derived(weekDays(value, weekStart));
</script>

<!-- The selected day's week on iPhone: tap a day to show it. -->
<div class="grid grid-cols-7 border-b border-border px-1 pb-1.5">
  {#each days as day (day)}
    {@const d = parseDay(day)}
    {@const isSel = day === value}
    {@const isToday = day === today}
    <button
      type="button"
      aria-label={d.toDateString()}
      aria-pressed={isSel}
      class="flex flex-col items-center gap-0.5"
      onclick={() => onselect(day)}
    >
      <span class="text-xs text-fg-subtle">{d.toLocaleDateString("en-GB", { weekday: "narrow" })}</span>
      <span
        class={cn(
          "flex size-8 items-center justify-center rounded-full text-base tabular-nums",
          isSel
            ? isToday
              ? "bg-accent font-semibold text-accent-fg"
              : "bg-fg font-semibold text-bg"
            : isToday
              ? "font-semibold text-accent"
              : "text-fg",
        )}>{d.getDate()}</span
      >
      <span class={cn("size-1 rounded-full", marks.has(day) && !isSel ? "bg-fg-subtle" : "bg-transparent")}></span>
    </button>
  {/each}
</div>
