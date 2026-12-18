<script lang="ts">
import Trophy from "@lucide/svelte/icons/trophy";
import { cn } from "#lib/ui/cn.ts";
import { pop } from "#lib/ui/pop.ts";
import Tooltip from "#lib/ui/Tooltip.svelte";
import { dayStanding, dayStatus } from "./day.svelte.ts";

let {
  day,
  tally = false,
}: {
  day: string;
  /** Also count the days won lately, once there are enough to mean something. */
  tally?: boolean;
} = $props();
let won = $derived(dayStatus(day).won);
let standing = $derived(dayStanding.consistency);
let count = $derived(tally && standing.days >= 7 ? standing.won : undefined);
let label = $derived(
  [
    won && "Day won",
    count !== undefined && `${count} of the last ${standing.days} days won`,
    count !== undefined &&
      standing.previous.days &&
      `${standing.previous.won} the 30 before`,
  ]
    .filter(Boolean)
    .join(" · "),
);
</script>

<!-- Solid once the day is won. -->
{#if won || count !== undefined}
  <Tooltip {label}>
    {#snippet trigger({ props })}
      {#key won}
        <span {...props} role="status" aria-label={label} in:pop={{ duration: won ? 480 : 0 }}
          class={cn("flex h-7 items-center gap-1 rounded-full px-2.5 text-sm font-medium tabular-nums", won ? "bg-habit-fill text-bg" : "bg-habit-fill/12 text-habit")}>
          <Trophy class="size-3.5" strokeWidth={2.25} />{count}
        </span>
      {/key}
    {/snippet}
  </Tooltip>
{/if}
