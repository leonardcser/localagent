<script lang="ts">
import CalendarDays from "@lucide/svelte/icons/calendar-days";
import { tick } from "svelte";
import { addDays, dueDay, parseDay } from "#lib/domain/dates.ts";
import {
  agenda,
  flatten,
  isOpen,
  type TaskGroup,
} from "#lib/domain/taskQuery.ts";
import { areasOf, matchesFilter, sortRules } from "#lib/domain/taskView.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Calendar from "#lib/ui/Calendar.svelte";
import Page from "#lib/ui/Page.svelte";
import Popover from "#lib/ui/Popover.svelte";
import Toolbar from "#lib/ui/Toolbar.svelte";
import AddButton from "./AddButton.svelte";
import ListSkeleton from "./ListSkeleton.svelte";
import QuickAdd from "./QuickAdd.svelte";
import TaskGroups from "./TaskGroups.svelte";
import ViewMenu from "./ViewMenu.svelte";
import { loadView, saveView } from "./viewStore.ts";

let options = $state(loadView("upcoming"));
$effect(() => {
  saveView("upcoming", options);
});
let rules = $derived(sortRules[options.sort]);
let areas = $derived(areasOf(tasks.all.filter((t) => t.due && isOpen(t))));

let groups = $derived(
  agenda(
    tasks.all.filter((t) => matchesFilter(t, options)),
    tasks.today,
    tasks.lingering,
    rules,
  ),
);
let count = $derived(flatten(groups).filter(isOpen).length);
let marks = $derived(
  new Set(
    tasks.all.filter((t) => t.due && isOpen(t)).map((t) => dueDay(t.due ?? "")),
  ),
);

let scrollEl = $state<HTMLElement>();
let pickerOpen = $state(false);
let picked = $state<string | undefined>();
let month = $state(tasks.today);
let monthLabel = $derived(
  parseDay(month).toLocaleDateString("en-GB", { month: "long" }),
);

/** Scrolls to the day, or to the group holding it (a month), or the next one. */
async function jump(day: string) {
  picked = day;
  pickerOpen = false;
  await tick();
  const sections = [
    ...(scrollEl?.querySelectorAll<HTMLElement>("[data-day]") ?? []),
  ];
  const target =
    sections.find((s) => s.dataset.day === day) ??
    sections.findLast((s) => (s.dataset.day ?? "") <= day) ??
    sections[0];
  // Month groups: jump to the first row on or after the day.
  const row = [
    ...(target?.querySelectorAll<HTMLElement>("[data-due]") ?? []),
  ].find((r) => (r.dataset.due ?? "") >= day);
  (row ?? target)?.scrollIntoView({ block: "start", behavior: "smooth" });
}

let defaults = $derived({ due: addDays(tasks.today, 1) });
</script>

{#snippet emptyDay(_group: TaskGroup)}
  <span class="sr-only">Nothing scheduled</span>
{/snippet}

<Page title="Upcoming" subtitle={tasks.loaded && count ? String(count) : undefined} bind:scrollEl class="max-md:pb-24">
  {#snippet actions()}
    <Toolbar label="Upcoming actions">
      <ViewMenu bind:value={options} {areas} />
      <Popover bind:open={pickerOpen} align="end">
        {#snippet trigger({ props })}
          <Button {...props} icon={CalendarDays} variant="ghost">{monthLabel}</Button>
        {/snippet}
        <Calendar value={picked} bind:month {marks} onselect={jump} />
      </Popover>
    </Toolbar>
  {/snippet}

  <QuickAdd {defaults} placeholder="New task for tomorrow" />

  {#if !tasks.loaded}
    <ListSkeleton />
  {:else}
    <TaskGroups {groups} label="Upcoming" showDate={false} empty={emptyDay} {rules} />
  {/if}
</Page>

<AddButton />
