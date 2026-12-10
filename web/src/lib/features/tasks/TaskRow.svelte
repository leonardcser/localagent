<script lang="ts">
import AlignLeft from "@lucide/svelte/icons/align-left";
import Bell from "@lucide/svelte/icons/bell";
import CornerLeftUp from "@lucide/svelte/icons/corner-left-up";
import Flag from "@lucide/svelte/icons/flag";
import ListChecks from "@lucide/svelte/icons/list-checks";
import Repeat from "@lucide/svelte/icons/repeat";
import type { Task } from "#lib/api/types.ts";
import { dueDay } from "#lib/domain/dates.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Checkbox from "#lib/ui/Checkbox.svelte";
import { cn } from "#lib/ui/cn.ts";
import DateChip from "#lib/ui/DateChip.svelte";
import LinkChip from "#lib/ui/LinkChip.svelte";
import ListRow from "#lib/ui/ListRow.svelte";
import Tag from "#lib/ui/Tag.svelte";
import { toggleDone } from "./actions.ts";
import { swipe } from "./swipe.ts";
import { taskUi } from "./taskUi.svelte.ts";

let {
  task,
  rows,
  showDate = true,
  hideTag,
  card = false,
}: {
  task: Task;
  /** The rows of the view in order, for shift-click ranges. */
  rows: Task[];
  /** False where the group heading already says the day. */
  showDate?: boolean;
  /** A tag the context already says (the area of the page or group). */
  hideTag?: string;
  /** Board card: meta under the title, raised background. */
  card?: boolean;
} = $props();

let done = $derived(task.status === "done");
let subtasks = $derived(tasks.subtasksOf(task.id));
let subDone = $derived(subtasks.filter((s) => s.status === "done").length);
let parent = $derived(
  task.parentId ? tasks.byId.get(task.parentId) : undefined,
);
let tags = $derived((task.tags ?? []).filter((t) => t !== hideTag));
let hasMeta = $derived(
  !!(
    parent ||
    task.progress !== undefined ||
    tags.length ||
    subtasks.length ||
    task.recurrence ||
    task.reminders?.length ||
    task.description
  ),
);
</script>

{#snippet leading()}
  <Checkbox
    checked={done}
    progress={task.status === "doing"}
    percent={task.progress}
    label={done ? `Reopen ${task.title}` : `Complete ${task.title}`}
    onchange={() => toggleDone([task.id])}
  />
{/snippet}

{#snippet meta()}
  {#if parent}
    <span class="inline-flex min-w-0 items-center gap-1 truncate">
      <CornerLeftUp class="size-3 shrink-0" strokeWidth={2} />{parent.title}
    </span>
  {/if}
  {#if task.progress !== undefined}
    <span class="tabular-nums text-accent" aria-label="{task.progress}% done">{task.progress}%</span>
  {/if}
  {#if subtasks.length}
    <span class="inline-flex items-center gap-1 tabular-nums" aria-label="{subDone} of {subtasks.length} subtasks done">
      <ListChecks class="size-3.5" strokeWidth={1.75} />{subDone}/{subtasks.length}
    </span>
  {/if}
  {#if task.recurrence}<Repeat class="size-3.5 shrink-0" strokeWidth={1.75} aria-label="Repeats" />{/if}
  {#if task.reminders?.length && !done}<Bell class="size-3.5 shrink-0" strokeWidth={1.75} aria-label="Reminder" />{/if}
  {#if task.description}<AlignLeft class="size-3.5 shrink-0" strokeWidth={1.75} aria-label="Has notes" />{/if}
  {#each tags as tag (tag)}<Tag {tag} class="shrink-0" />{/each}
{/snippet}

{#snippet trailing()}
  {#if task.url}<LinkChip url={task.url} />{/if}
  {#if task.due && (showDate || done)}<DateChip due={task.due} {done} />{/if}
  {#if task.flagged}
    <Flag class="size-3.5 fill-current text-danger" strokeWidth={2} aria-label="Flagged" />
  {/if}
{/snippet}

<ListRow
  data-task-id={task.id}
  data-sort-id={task.id}
  data-due={task.due ? dueDay(task.due) : undefined}
  selected={taskUi.selected.has(task.id)}
  muted={done}
  metaInline={!card}
  {leading}
  meta={hasMeta ? meta : undefined}
  trailing={task.url || task.due || task.flagged ? trailing : undefined}
  class={cn(
    "transition-[opacity,background-color] duration-150 data-[swipe=left]:bg-selected data-[swipe=right]:bg-selected",
    card && "bg-raised shadow-[0_0_0_1px_var(--color-border)] items-start py-2 [&>span:first-child]:mt-px",
  )}
  onclick={(e) => taskUi.click(task, e, rows)}
  {@attach swipe({ right: () => toggleDone([task.id]), left: () => taskUi.open(task.id, "date") })}
>
  {task.title}
</ListRow>
