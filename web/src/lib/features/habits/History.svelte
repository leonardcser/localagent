<script lang="ts">
import Dialog from "#lib/ui/Dialog.svelte";
import MonthCalendar from "./MonthCalendar.svelte";

let {
  open = $bindable(),
  day,
  select,
}: { open: boolean; day: string; select: (day: string) => void } = $props();
</script>

<!-- The month calendar as a sheet, where there's no room for the pane. -->
<Dialog bind:open title="Habit history" bare>
  <MonthCalendar {day} close={() => (open = false)} select={(d) => { select(d); open = false }} />
</Dialog>
