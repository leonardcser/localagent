<script lang="ts">
import CalendarX from "@lucide/svelte/icons/calendar-x";
import { dateShortcuts, dueDay, dueLabel } from "#lib/domain/dates.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import Calendar from "#lib/ui/Calendar.svelte";
import OptionItem from "#lib/ui/OptionItem.svelte";

let {
  value,
  clearLabel = "Remove date",
  onchange,
}: {
  /** Current due value, if any. */
  value?: string;
  clearLabel?: string;
  /** A day "YYYY-MM-DD", or null to clear. */
  onchange: (day: string | null) => void;
} = $props();
</script>

<div class="flex flex-col gap-2">
  <div class="flex flex-col">
    {#each dateShortcuts(clock.today) as s (s.label)}
      <OptionItem
        label={s.label}
        hint={s.label === "Today" || s.label === "Tomorrow" ? undefined : dueLabel(s.day, clock.today)}
        checked={!!value && dueDay(value) === s.day}
        onclick={() => onchange(s.day)}
      />
    {/each}
  </div>
  <div class="border-t border-border pt-2">
    <Calendar value={value ? dueDay(value) : undefined} onselect={(d) => onchange(d)} />
  </div>
  {#if value}
    <div class="border-t border-border pt-1">
      <OptionItem icon={CalendarX} label={clearLabel} onclick={() => onchange(null)} />
    </div>
  {/if}
</div>
