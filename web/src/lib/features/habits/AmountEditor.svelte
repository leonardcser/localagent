<script lang="ts">
import type { Habit } from "#lib/api/types.ts";
import { dayHeading } from "#lib/domain/dates.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import Dialog from "#lib/ui/Dialog.svelte";
import AmountPanel from "./AmountPanel.svelte";
import IconBadge from "#lib/features/icons/IconBadge.svelte";

let {
  habit,
  day,
  open = $bindable(),
}: {
  habit: Habit;
  day: string;
  open: boolean;
} = $props();
</script>

<Dialog bind:open title={habit.title} subtitle={dayHeading(day, clock.today)} size="sm">
  {#snippet leading()}<IconBadge look={habit} />{/snippet}
  <AmountPanel {habit} {day} />
</Dialog>
