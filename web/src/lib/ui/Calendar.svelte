<script lang="ts">
import ChevronLeft from "@lucide/svelte/icons/chevron-left";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import { type DateValue, parseDate } from "@internationalized/date";
import { Calendar } from "bits-ui";
import { untrack } from "svelte";
import { clock } from "#lib/stores/clock.svelte.ts";
import { weekStart } from "#lib/stores/weekStart.svelte.ts";
import { cn } from "./cn.ts";
import IconButton from "./IconButton.svelte";

let {
  value,
  onselect,
  marks,
  month = $bindable(),
  class: className,
}: {
  /** Selected day, "YYYY-MM-DD". */
  value?: string;
  onselect: (day: string) => void;
  /** Days that get a dot (days with tasks). */
  marks?: ReadonlySet<string>;
  /** The visible month as a day in it, "YYYY-MM-DD". */
  month?: string;
  class?: string;
} = $props();

const locale = typeof navigator === "undefined" ? "en-GB" : navigator.language;

let selected = $derived<DateValue | undefined>(
  value ? parseDate(value.slice(0, 10)) : undefined,
);
let placeholder = $state<DateValue>(
  parseDate(untrack(() => month ?? value ?? clock.today).slice(0, 10)),
);
$effect(() => {
  if (month && month.slice(0, 7) !== placeholder.toString().slice(0, 7))
    placeholder = parseDate(month.slice(0, 10));
});
</script>

<!-- A compact month grid: date pickers and the Upcoming month picker. Today
     is the day that counts, which runs past midnight until the day ends. -->
<Calendar.Root
  type="single"
  value={selected}
  bind:placeholder
  onPlaceholderChange={(p) => (month = p.toString())}
  onValueChange={(v) => v && onselect(v.toString())}
  weekdayFormat="short"
  {locale}
  weekStartsOn={weekStart.day}
  fixedWeeks
  preventDeselect
  class={cn("w-60 select-none touch:w-72", className)}
>
  {#snippet children({ months, weekdays })}
    <Calendar.Header class="flex h-ctl-sm items-center justify-between pb-1 touch:h-ctl-md">
      <Calendar.Heading class="pl-1.5 text-base font-semibold text-fg" />
      <div class="flex items-center gap-1">
        <Calendar.PrevButton>
          {#snippet child({ props })}
            <IconButton {...props} size="sm" icon={ChevronLeft} label="Previous month" tooltip={false} />
          {/snippet}
        </Calendar.PrevButton>
        <Calendar.NextButton>
          {#snippet child({ props })}
            <IconButton {...props} size="sm" icon={ChevronRight} label="Next month" tooltip={false} />
          {/snippet}
        </Calendar.NextButton>
      </div>
    </Calendar.Header>
    {#each months as m (m.value.toString())}
      <Calendar.Grid class="w-full border-collapse">
        <Calendar.GridHead>
          <Calendar.GridRow class="grid grid-cols-7">
            {#each weekdays as day (day)}
              <Calendar.HeadCell class="flex h-6 items-center justify-center text-xs font-normal text-fg-subtle">
                {day.slice(0, 2)}
              </Calendar.HeadCell>
            {/each}
          </Calendar.GridRow>
        </Calendar.GridHead>
        <Calendar.GridBody>
          {#each m.weeks as week, i (i)}
            <Calendar.GridRow class="grid grid-cols-7">
              {#each week as date (date.toString())}
                <Calendar.Cell {date} month={m.value} class="flex items-center justify-center p-px">
                  <Calendar.Day
                    class={cn(
                      "relative flex size-ctl-sm items-center justify-center rounded-md text-sm tabular-nums text-fg outline-none transition-colors duration-100",
                      "hover:bg-hover focus-visible:outline-2 focus-visible:outline-accent",
                      date.toString() === clock.today && "font-semibold not-data-[selected]:text-accent",
                      "data-[outside-month]:text-fg-subtle/60",
                      "data-[selected]:bg-accent data-[selected]:text-accent-fg data-[selected]:hover:bg-accent",
                    )}
                  >
                    {date.day}
                    {#if marks?.has(date.toString())}
                      <span class="absolute bottom-0.5 size-1 rounded-full bg-current opacity-60"></span>
                    {/if}
                  </Calendar.Day>
                </Calendar.Cell>
              {/each}
            </Calendar.GridRow>
          {/each}
        </Calendar.GridBody>
      </Calendar.Grid>
    {/each}
  {/snippet}
</Calendar.Root>
