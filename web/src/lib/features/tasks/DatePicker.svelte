<script lang="ts">
import CalendarIcon from "@lucide/svelte/icons/calendar";
import ChevronLeft from "@lucide/svelte/icons/chevron-left";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import Clock from "@lucide/svelte/icons/clock";
import X from "@lucide/svelte/icons/x";
import { Popover, Calendar } from "bits-ui";
import { parseDate, type DateValue } from "@internationalized/date";
import {
  addDays,
  localDay,
  weekStartsOn as localeWeekStart,
} from "#lib/domain/dates.ts";

let {
  value = "",
  onchange,
}: {
  value: string;
  onchange: (date: string) => void;
} = $props();

let open = $state(false);
let timeValue = $state("");
const locale = navigator.language || "en-US";
const weekStartsOn = localeWeekStart(locale);

// Parse "YYYY-MM-DD" or "YYYY-MM-DDTHH:MM" into date part and time part
function parseDueDate(v: string): { date: string; time: string } {
  if (!v) return { date: "", time: "" };
  if (v.includes("T")) {
    const [d, t] = v.split("T");
    return { date: d, time: t };
  }
  return { date: v, time: "" };
}

let datePart = $derived(parseDueDate(value).date);

// Sync timeValue from prop on open
function syncTime() {
  timeValue = parseDueDate(value).time;
}

let calendarValue = $derived<DateValue | undefined>(
  datePart ? parseDate(datePart) : undefined,
);

function emitValue(date: string, time: string) {
  if (!date) {
    onchange("");
    return;
  }
  onchange(time ? `${date}T${time}` : date);
}

function handleDateSelect(v: DateValue | undefined) {
  if (v) {
    emitValue(v.toString(), timeValue);
  }
  open = false;
}

function handleTimeChange(e: Event) {
  const input = e.target as HTMLInputElement;
  timeValue = input.value;
  if (datePart) {
    emitValue(datePart, timeValue);
  }
}

function clearTime() {
  timeValue = "";
  if (datePart) {
    emitValue(datePart, "");
  }
}

function clear() {
  timeValue = "";
  onchange("");
}

function formatDisplay(v: string): string {
  const { date, time } = parseDueDate(v);
  if (!date) return "";
  const todayStr = localDay();
  const tomorrowStr = addDays(todayStr, 1);
  let label: string;
  if (date === todayStr) label = "Today";
  else if (date === tomorrowStr) label = "Tomorrow";
  else {
    const d = new Date(date + "T00:00:00");
    label = d.toLocaleDateString("en-US", { month: "short", day: "numeric" });
  }
  if (time) {
    const [h, m] = time.split(":");
    const hour = parseInt(h);
    const suffix = hour >= 12 ? "pm" : "am";
    const h12 = hour === 0 ? 12 : hour > 12 ? hour - 12 : hour;
    label += ` ${h12}:${m}${suffix}`;
  }
  return label;
}
</script>

<Popover.Root bind:open onOpenChange={(o) => { if (o) syncTime(); }}>
  <Popover.Trigger
    class="flex items-center gap-1.5 rounded-lg border border-border bg-fill px-2 py-1 text-sm text-fg outline-none hover:border-border-strong focus:border-accent"
  >
    <CalendarIcon class="size-[12px] text-fg-subtle" strokeWidth={1.75} />
    {#if value}
      <span>{formatDisplay(value)}</span>
      <button
        type="button"
        class="ml-0.5 rounded p-0.5 text-fg-subtle hover:text-fg-muted"
        onclick={(e) => {
          e.stopPropagation();
          clear();
        }}
      >
        <X class="size-[10px]" strokeWidth={1.75} />
      </button>
    {:else}
      <span class="text-fg-subtle">No date</span>
    {/if}
  </Popover.Trigger>

  <Popover.Portal>
    <Popover.Content
      side="bottom"
      align="end"
      sideOffset={4}
      class="z-50 rounded-lg border border-border bg-raised p-2 shadow-float"
    >
      <Calendar.Root
        type="single"
        value={calendarValue}
        onValueChange={handleDateSelect}
        weekdayFormat="short"
        locale={locale}
        {weekStartsOn}
        fixedWeeks
        class="w-full"
      >
        {#snippet children({ months, weekdays })}
          <Calendar.Header class="flex items-center justify-between px-1 pb-2">
            <Calendar.PrevButton
              class="flex h-6 w-6 items-center justify-center rounded-md text-fg-subtle hover:bg-hover hover:text-fg-muted"
            >
              <ChevronLeft class="size-[14px]" strokeWidth={1.75} />
            </Calendar.PrevButton>
            <Calendar.Heading
              class="text-sm font-medium text-fg"
            />
            <Calendar.NextButton
              class="flex h-6 w-6 items-center justify-center rounded-md text-fg-subtle hover:bg-hover hover:text-fg-muted"
            >
              <ChevronRight class="size-[14px]" strokeWidth={1.75} />
            </Calendar.NextButton>
          </Calendar.Header>

          {#each months as month}
            <Calendar.Grid class="w-full border-collapse">
              <Calendar.GridHead>
                <Calendar.GridRow class="flex w-full">
                  {#each weekdays as day}
                    <Calendar.HeadCell
                      class="flex-1 pb-1 text-center text-xs text-fg-subtle"
                    >
                      {day.slice(0, 2)}
                    </Calendar.HeadCell>
                  {/each}
                </Calendar.GridRow>
              </Calendar.GridHead>
              <Calendar.GridBody>
                {#each month.weeks as week}
                  <Calendar.GridRow class="flex w-full">
                    {#each week as date}
                      <Calendar.Cell
                        {date}
                        month={month.value}
                        class="flex-1 p-0 text-center"
                      >
                        <Calendar.Day
                          class="inline-flex h-7 w-7 items-center justify-center rounded-md text-xs text-fg-muted outline-none hover:bg-hover data-[selected]:bg-accent data-[selected]:text-white data-[today]:font-semibold data-[today]:text-accent data-[selected]:data-[today]:text-white data-[outside-month]:text-fg-subtle/30 data-[disabled]:text-fg-subtle/30"
                        >
                          {date.day}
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

      <!-- Time input -->
      <div class="mt-2 flex items-center gap-2 border-t border-border pt-2">
        <Clock class="size-[12px] text-fg-subtle" strokeWidth={1.75} />
        <input
          type="time"
          value={timeValue}
          onchange={handleTimeChange}
          class="flex-1 rounded-md border border-border bg-fill px-2 py-1 text-xs text-fg outline-none focus:border-accent"
        />
        {#if timeValue}
          <button
            type="button"
            class="rounded p-0.5 text-fg-subtle hover:text-fg-muted"
            onclick={clearTime}
          >
            <X class="size-[10px]" strokeWidth={1.75} />
          </button>
        {/if}
      </div>
    </Popover.Content>
  </Popover.Portal>
</Popover.Root>
