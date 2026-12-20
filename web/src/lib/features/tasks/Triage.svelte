<script lang="ts">
import CalendarClock from "@lucide/svelte/icons/calendar-clock";
import CalendarIcon from "@lucide/svelte/icons/calendar";
import CalendarX from "@lucide/svelte/icons/calendar-x";
import ListChecks from "@lucide/svelte/icons/list-checks";
import Star from "@lucide/svelte/icons/star";
import Sunrise from "@lucide/svelte/icons/sunrise";
import Trash2 from "@lucide/svelte/icons/trash-2";
import type { Task } from "#lib/api/types.ts";
import { addDays } from "#lib/domain/dates.ts";
import { SLIP_LIMIT, slips } from "#lib/domain/priority.ts";
import { addBlockFor } from "#lib/features/calendar/calendar.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Menu from "#lib/ui/Menu.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import MenuSeparator from "#lib/ui/MenuSeparator.svelte";
import { remove, setDue } from "./actions.ts";
import { taskUi } from "./taskUi.svelte.ts";

let { task }: { task: Task } = $props();
// A task that keeps slipping is usually too big or unclear: lead with that.
let slipped = $derived(slips(task, clock.today));
let stuck = $derived(slipped >= SLIP_LIMIT);
let ids = $derived([task.id]);
</script>

{#snippet rescue()}
  <MenuItem icon={ListChecks} label="Break it down" onSelect={() => taskUi.open(task.id)} />
  <MenuItem icon={CalendarClock} label="Book time for it" onSelect={() => addBlockFor({ taskId: task.id })} />
  <MenuItem icon={CalendarX} label="Someday" onSelect={() => setDue(ids, null)} />
  <MenuItem icon={Trash2} label="Drop it" danger onSelect={() => remove(ids)} />
{/snippet}

{#snippet replan()}
  <MenuItem icon={Star} label="Today" onSelect={() => setDue(ids, clock.today)} />
  <MenuItem icon={Sunrise} label="Tomorrow" onSelect={() => setDue(ids, addDays(clock.today, 1))} />
  <MenuItem icon={CalendarIcon} label="Pick a day…" onSelect={() => taskUi.open(task.id, "date")} />
{/snippet}

<!-- Morning triage: every unfinished task gets a decision, not a silent rollover. -->
<Menu>
  {#snippet trigger({ props })}
    <Button {...props} size="sm" variant={stuck ? "secondary" : "ghost"} class={stuck ? "text-streak" : ""}>Decide</Button>
  {/snippet}
  {#if stuck}
    <p class="max-w-56 px-2 pt-1 pb-1.5 text-sm text-fg-subtle">Postponed {slipped} times. Make it smaller, book it, or let it go.</p>
    {@render rescue()}
    <MenuSeparator />
    {@render replan()}
  {:else}
    {@render replan()}
    <MenuSeparator />
    {@render rescue()}
  {/if}
</Menu>
