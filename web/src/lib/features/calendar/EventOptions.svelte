<script lang="ts">
import type { Snippet } from "svelte";
import type { Entry } from "#lib/api/types.ts";
import { markColor } from "#lib/features/areas/areaColor.ts";
import RecurrencePicker from "#lib/features/tasks/RecurrencePicker.svelte";
import { describeRecurrence } from "#lib/domain/recurrence.ts";
import {
  describeReminders,
  reminderOptions,
  toggleReminder,
} from "#lib/domain/reminders.ts";
import { calendars } from "#lib/stores/calendars.svelte.ts";
import { cn } from "#lib/ui/cn.ts";
import OptionItem from "#lib/ui/OptionItem.svelte";
import Popover from "#lib/ui/Popover.svelte";
import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
import { calendarHue } from "./calendarColor.ts";

export type EventOptionValues = Pick<
  Entry,
  "calendarId" | "busy" | "reminders"
> & { rrule?: string | null };

let {
  value,
  timed,
  onchange,
}: {
  value: EventOptionValues;
  /** Timed events take reminders in minutes; all-day ones in days. */
  timed: boolean;
  onchange: (patch: Partial<EventOptionValues>) => void;
} = $props();

let open = $state({ repeat: false, calendar: false, remind: false });
let calendar = $derived(calendars.byId.get(value.calendarId));
// The reminder options only look at whether a due value has a time.
let reminderDue = $derived(timed ? "T" : "");
let showAs = $derived(value.busy ? "busy" : "free");

function label(minutes: number, text: string) {
  return minutes === 0 && timed ? "At start" : text;
}
</script>

{#snippet field(key: keyof typeof open, text: string | undefined, content: Snippet, mark?: number)}
  <Popover bind:open={open[key]} class="p-1.5">
    {#snippet trigger({ props })}
      <button
        {...props}
        type="button"
        class={cn(
          "-ml-2 flex h-ctl-sm min-w-0 items-center gap-2 justify-self-start rounded-md px-2 text-left text-base outline-none hover:bg-hover focus-visible:bg-hover data-[state=open]:bg-hover touch:h-ctl-md",
          text ? "text-fg" : "text-fg-subtle",
        )}
      >
        {#if mark !== undefined}
          <span class="size-2.5 shrink-0 rounded-full" style:background={markColor(mark)}></span>
        {/if}
        <span class="truncate">{text ?? "Add"}</span>
      </button>
    {/snippet}
    {@render content()}
  </Popover>
{/snippet}

{#snippet repeatContent()}
  <RecurrencePicker
    value={value.rrule ?? undefined}
    onchange={(rrule) => {
      open.repeat = false;
      onchange({ rrule });
    }}
  />
{/snippet}

{#snippet calendarContent()}
  <div class="flex w-56 flex-col">
    {#each calendars.local as c (c.id)}
      <OptionItem
        label={c.name}
        checked={c.id === value.calendarId}
        onclick={() => {
          open.calendar = false;
          if (c.id !== value.calendarId) onchange({ calendarId: c.id });
        }}
      />
    {/each}
  </div>
{/snippet}

{#snippet remindContent()}
  <div class="flex w-56 flex-col">
    {#each reminderOptions(reminderDue) as o (o.minutes)}
      <OptionItem
        label={label(o.minutes, o.label)}
        checked={value.reminders.includes(o.minutes)}
        onclick={() => onchange({ reminders: toggleReminder(value.reminders, o.minutes) })}
      />
    {/each}
    <p class="px-2 pt-1.5 pb-0.5 text-sm text-fg-subtle">Sent as a notification on your devices.</p>
  </div>
{/snippet}

<div class="grid grid-cols-[4.5rem_minmax(0,1fr)] items-center gap-x-3 gap-y-1 text-sm text-fg-muted">
  <span>Repeat</span>
  {@render field("repeat", value.rrule ? describeRecurrence(value.rrule) : "Does not repeat", repeatContent)}
  {#if calendars.local.length > 1}
    <span>Calendar</span>
    {@render field("calendar", calendar?.name, calendarContent, calendarHue(calendar))}
  {/if}
  <span>Show as</span>
  <SegmentedControl
    size="sm"
    label="Show as"
    options={[
      { value: "busy", label: "Busy" },
      { value: "free", label: "Free" },
    ]}
    bind:value={() => showAs, (v) => onchange({ busy: v === "busy" })}
    class="my-1 w-full max-w-56"
  />
  <span>Remind</span>
  {@render field("remind", describeReminders(value.reminders, reminderDue) || undefined, remindContent)}
</div>
