<script lang="ts">
import Moon from "@lucide/svelte/icons/moon";
import { formatMinutes } from "#lib/domain/calendar.ts";
import { parseDay } from "#lib/domain/dates.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import Tooltip from "#lib/ui/Tooltip.svelte";

let day = $derived(parseDay(clock.today));
const weekday = (length: "long" | "short") =>
  day.toLocaleDateString("en-GB", { weekday: length });
let until = $derived(formatMinutes(clock.dayEnd));
</script>

<!-- Past midnight, before the day ends: today is still the day before. -->
{#if clock.lateNight}
  <Tooltip label="Until {until}, check-ins and done tasks count for {weekday('long')}">
    {#snippet trigger({ props })}
      <span {...props} class="inline-flex shrink-0 items-center gap-1 rounded-full bg-fill px-2 py-0.5 text-sm font-medium whitespace-nowrap text-fg-muted">
        <Moon class="size-3.5" aria-hidden="true" />Still
        <span class="sm:hidden">{weekday('short')}</span><span class="max-sm:hidden">{weekday('long')} · until {until}</span>
      </span>
    {/snippet}
  </Tooltip>
{/if}
