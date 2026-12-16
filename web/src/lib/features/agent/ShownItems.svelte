<script lang="ts">
import type { Shown } from "#lib/domain/shown.ts";
import GoalRow from "#lib/features/goals/GoalRow.svelte";
import HabitRow from "#lib/features/habits/HabitRow.svelte";
import {
  habitBlocks,
  routine,
  stackCard,
} from "#lib/features/habits/routine.ts";
import TaskContextMenu from "#lib/features/tasks/TaskContextMenu.svelte";
import TaskRow from "#lib/features/tasks/TaskRow.svelte";
import { clock } from "#lib/stores/clock.svelte.ts";
import { entries } from "#lib/stores/entries.svelte.ts";
import { goals } from "#lib/stores/goals.svelte.ts";
import { habits } from "#lib/stores/habits.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import List from "#lib/ui/List.svelte";
import ListSection from "#lib/ui/ListSection.svelte";

// Items the agent showed, drawn live: they change as the user or the agent
// changes them, and drop out once deleted.
let { view }: { view: Shown } = $props();

const headings = { tasks: "Tasks", habits: "Habits", goals: "Goals" };

let day = $derived(view.day ?? clock.today);
let pick = <T,>(byId: Map<string, T>) =>
  view.ids.flatMap((id) => byId.get(id) ?? []);
let taskRows = $derived(view.kind === "tasks" ? pick(tasks.byId) : []);
let goalRows = $derived(view.kind === "goals" ? pick(goals.byId) : []);
let habitRows = $derived.by(() => {
  if (view.kind !== "habits") return [];
  const rows = routine(habits.all, day);
  return view.ids.length
    ? rows.filter((r) => view.ids.includes(r.habit.id))
    : rows;
});
let blocks = $derived(view.kind === "habits" ? habitBlocks(day) : new Map());
let count = $derived(taskRows.length + goalRows.length + habitRows.length);

$effect(() => {
  if (view.kind === "tasks") void tasks.load();
  if (view.kind === "goals") void goals.load();
  if (view.kind === "habits") {
    void habits.load();
    const { from, to } = clock.span(day);
    void entries.cover(from, to);
  }
});
</script>

{#if count}
  <!-- A card with one inset: rows' hover fill sits as far from the bottom edge
       as from the sides, under a header aligned with the rows' text. -->
  <ListSection title={view.title ?? headings[view.kind]} {count} class="my-1 rounded-lg border border-border pt-1 pb-2 [--spacing-gutter:1rem]">
    {#if view.kind === "tasks"}
      <TaskContextMenu>
        <List label={view.title ?? headings.tasks}>
          {#each taskRows as task (task.id)}
            <div role="listitem"><TaskRow {task} rows={taskRows} /></div>
          {/each}
        </List>
      </TaskContextMenu>
    {:else if view.kind === "habits"}
      <List label={view.title ?? headings.habits}>
        {#each habitRows as r, i (r.id)}
          <div role="listitem" class={stackCard(habitRows, i)}>
            <HabitRow habit={r.habit} slot={r.slot} {day} times={blocks.get(r.habit.id) ?? []} />
          </div>
        {/each}
      </List>
    {:else}
      <List label={view.title ?? headings.goals}>
        {#each goalRows as goal (goal.id)}
          <div role="listitem"><GoalRow {goal} /></div>
        {/each}
      </List>
    {/if}
  </ListSection>
{/if}
