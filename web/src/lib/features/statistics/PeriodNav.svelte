<script lang="ts">
import ChevronLeft from "@lucide/svelte/icons/chevron-left";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import { parseDay } from "#lib/domain/dates.ts";
import type { Period } from "#lib/domain/statistics.ts";
import IconButton from "#lib/ui/IconButton.svelte";
import SegmentedControl from "#lib/ui/SegmentedControl.svelte";

let {
  period = $bindable(),
  offset = $bindable(),
  start,
  end,
}: {
  period: Period;
  /** Periods back from the latest; 0 ends today. */
  offset: number;
  start: string;
  end: string;
} = $props();
const options = (["7", "30", "90"] as const).map((value) => ({
  value,
  label: `${value} days`,
}));
const dates = new Intl.DateTimeFormat("en-GB", {
  day: "numeric",
  month: "short",
  year: "numeric",
});
</script>

<div class="flex flex-col-reverse justify-between gap-2 sm:flex-row sm:items-center">
  <div class="flex items-center justify-between gap-1 sm:-ml-2">
    <IconButton label="Previous period" icon={ChevronLeft} class="size-ctl-lg" onclick={() => offset++} />
    <!-- A fixed width keeps the arrows still as the range text changes. -->
    <h2 class="min-w-52 text-center font-semibold tabular-nums max-[365px]:text-sm" aria-live="polite">{dates.formatRange(parseDay(start), parseDay(end))}</h2>
    <IconButton label="Next period" icon={ChevronRight} class="size-ctl-lg" disabled={!offset} onclick={() => offset--} />
  </div>
  <SegmentedControl label="Date range" {options}
    bind:value={() => String(period) as "7" | "30" | "90", (value) => { period = Number(value) as Period; offset = 0 }} />
</div>
