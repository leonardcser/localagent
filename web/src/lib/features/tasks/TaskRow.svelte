<script lang="ts">
import AlignLeft from "@lucide/svelte/icons/align-left";
import Bell from "@lucide/svelte/icons/bell";
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import CornerLeftUp from "@lucide/svelte/icons/corner-left-up";
import Flag from "@lucide/svelte/icons/flag";
import ListChecks from "@lucide/svelte/icons/list-checks";
import Repeat from "@lucide/svelte/icons/repeat";
import Timer from "@lucide/svelte/icons/timer";
import type { Task } from "#lib/api/types.ts";
import { dueDay, roughDuration } from "#lib/domain/dates.ts";
import { deadlineOf, dueOf } from "#lib/domain/taskDates.ts";
import {
  priorityLabels,
  priorityTone,
  SLIP_LIMIT,
  slips,
} from "#lib/domain/priority.ts";
import { lookColor, lookIcon } from "#lib/features/icons/icons.ts";
import { projects } from "#lib/stores/projects.svelte.ts";
import { sessions } from "#lib/stores/sessions.svelte.ts";
import { tags as tagStore } from "#lib/stores/tags.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Checkbox from "#lib/ui/Checkbox.svelte";
import { cn } from "#lib/ui/cn.ts";
import DateChip from "#lib/ui/DateChip.svelte";
import LinkChip from "#lib/ui/LinkChip.svelte";
import ListRow from "#lib/ui/ListRow.svelte";
import Tag from "#lib/ui/Tag.svelte";
import { toggleDone } from "./actions.ts";
import Triage from "./Triage.svelte";
import { swipe } from "./swipe.ts";
import { taskUi } from "./taskUi.svelte.ts";
import TaskRow from "./TaskRow.svelte";

let {
  task,
  rows,
  showDate = true,
  hideTag,
  hideProject,
  card = false,
  triage = false,
  nested = false,
}: {
  task: Task;
  /** The rows of the view in order, for shift-click ranges. */
  rows: Task[];
  /** False where the group heading already says the day. */
  showDate?: boolean;
  /** A tag id the context already says (the area of the page or group). */
  hideTag?: string;
  /** A project id the context already says (the project page). */
  hideProject?: string;
  /** Board card: meta under the title, raised background. */
  card?: boolean;
  /** Its day passed: offer the choices instead of a silent rollover. */
  triage?: boolean;
  /** Shown under its parent's row. */
  nested?: boolean;
} = $props();

let cancelled = $derived(task.status === "cancelled");
let done = $derived(task.status === "done" || cancelled);
let due = $derived(dueOf(task));
let deadline = $derived(deadlineOf(task));
let subtasks = $derived(tasks.subtasksOf(task.id));
let subDone = $derived(
  subtasks.filter((s) => s.status === "done" || s.status === "cancelled")
    .length,
);
let parent = $derived(
  task.parentId && !nested ? tasks.byId.get(task.parentId) : undefined,
);
/** List rows fold their subtasks out under them; board cards only count them. */
let expandable = $derived(!card && !nested && subtasks.length > 0);
let expanded = $derived(expandable && taskUi.expanded.has(task.id));
let tags = $derived(
  task.tagIds.filter((id) => id !== hideTag).map((id) => tagStore.path(id)),
);
let project = $derived(
  task.projectId && task.projectId !== hideProject
    ? projects.byId.get(task.projectId)
    : undefined,
);
let spent = $derived(sessions.taskSpent(task.id));
let working = $derived(sessions.isRunning({ taskId: task.id }));
let slipped = $derived(slips(task));
let flag = $derived(task.priority !== "none");
let hasMeta = $derived(
  !!(
    parent ||
    project ||
    slipped ||
    task.progress !== undefined ||
    spent >= 60_000 ||
    tags.length ||
    (card && subtasks.length) ||
    task.rrule ||
    task.reminders.length ||
    task.notes
  ),
);
</script>

{#snippet leading()}
  <Checkbox
    checked={done}
    progress={task.status === "doing"}
    percent={task.progress}
    label={done ? `Reopen ${task.title}` : `Complete ${task.title}`}
    cancelled={cancelled}
    onchange={() => toggleDone([task.id])}
  />
{/snippet}

{#snippet meta()}
  {#if parent}
    <span class="inline-flex min-w-0 items-center gap-1 truncate">
      <CornerLeftUp class="size-3 shrink-0" strokeWidth={2} />{parent.title}
    </span>
  {/if}
  {#if project}
    {@const Icon = lookIcon(project.icon)}
    <span class="inline-flex min-w-0 items-center gap-1 truncate">
      <Icon class="size-3.5 shrink-0" color={lookColor(project)} strokeWidth={1.75} />{project.title}
    </span>
  {/if}
  {#if slipped && !done}
    <span class="tabular-nums {slipped >= SLIP_LIMIT ? 'font-medium text-streak' : ''}">Postponed {slipped}×</span>
  {/if}
  {#if task.progress !== undefined}
    <span class="tabular-nums text-accent" aria-label="{task.progress}% done">{task.progress}%</span>
  {/if}
  {#if spent >= 60_000}
    <span class="inline-flex items-center gap-1 tabular-nums {working ? 'text-focus' : ''}" aria-label="{roughDuration(spent)} spent">
      <Timer class="size-3.5" strokeWidth={1.75} />{roughDuration(spent)}
    </span>
  {/if}
  {#if card && subtasks.length}
    <span class="inline-flex items-center gap-1 tabular-nums" aria-label="{subDone} of {subtasks.length} subtasks done">
      <ListChecks class="size-3.5" strokeWidth={1.75} />{subDone}/{subtasks.length}
    </span>
  {/if}
  {#if task.rrule}<Repeat class="size-3.5 shrink-0" strokeWidth={1.75} aria-label="Repeats" />{/if}
  {#if task.reminders.length && !done}<Bell class="size-3.5 shrink-0" strokeWidth={1.75} aria-label="Reminder" />{/if}
  {#if task.notes}<AlignLeft class="size-3.5 shrink-0" strokeWidth={1.75} aria-label="Has notes" />{/if}
  {#each tags as tag (tag)}<Tag {tag} class="shrink-0" />{/each}
{/snippet}

{#snippet trailing()}
  {#if expandable}
    <button
      type="button"
      aria-expanded={expanded}
      aria-label="{expanded ? 'Hide' : 'Show'} subtasks, {subDone} of {subtasks.length} done"
      class="inline-flex h-6 items-center gap-1 rounded-sm px-1 tabular-nums hover:text-fg touch:h-8"
      onclick={() => taskUi.setExpanded(task.id, !expanded)}
    >
      <ListChecks class="size-3.5" strokeWidth={1.75} />{subDone}/{subtasks.length}
      <ChevronDown class="size-3.5 transition-transform {expanded ? '' : '-rotate-90'}" strokeWidth={2} />
    </button>
  {/if}
  {#if task.url}<LinkChip url={task.url} />{/if}
  {#if due && (showDate || done)}<DateChip {due} {done} />{/if}
  {#if deadline && !done}<DateChip due={deadline} deadline />{/if}
  {#if flag}
    <Flag class="size-3.5 fill-current {priorityTone[task.priority]}" strokeWidth={2} aria-label="{priorityLabels[task.priority]} priority" />
  {/if}
  {#if triage && !done}<Triage {task} />{/if}
{/snippet}

{#snippet row()}
  <ListRow
    data-task-id={task.id}
    data-sort-id={card ? task.id : undefined}
    data-sort-handle={card || nested ? undefined : ""}
    data-due={due ? dueDay(due) : undefined}
    selected={taskUi.selected.has(task.id)}
    muted={done}
    metaInline={!card}
    {leading}
    meta={hasMeta ? meta : undefined}
    trailing={expandable || task.url || due || deadline || flag || triage ? trailing : undefined}
    class={cn(
      "transition-[opacity,background-color] duration-150 data-[swipe=left]:bg-selected data-[swipe=right]:bg-selected",
      card && "bg-raised shadow-[0_0_0_1px_var(--color-border)] items-start py-2 [&>span:first-child]:mt-px",
    )}
    onclick={(e) => taskUi.click(task, e, rows)}
    {@attach swipe({ right: () => toggleDone([task.id]), left: () => taskUi.open(task.id, "date") })}
  >
    {#if cancelled}<s class="decoration-fg-subtle">{task.title}</s>{:else}{task.title}{/if}
  </ListRow>
{/snippet}

<!-- A list row is dragged with its subtasks, by the row itself. -->
{#if card || nested}
  {@render row()}
{:else}
  <div role="presentation" data-sort-id={task.id}>
    {@render row()}
    {#if expanded}
      <div class="pl-8">
        {#each subtasks as sub (sub.id)}
          <TaskRow task={sub} {rows} {showDate} {hideTag} {hideProject} nested />
        {/each}
      </div>
    {/if}
  </div>
{/if}
