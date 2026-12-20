<script lang="ts">
import Play from "@lucide/svelte/icons/play";
import Square from "@lucide/svelte/icons/square";
import X from "@lucide/svelte/icons/x";
import type { Task } from "#lib/api/types.ts";
import { duration, durationLabel } from "#lib/domain/dates.ts";
import { goalOf } from "#lib/domain/goals.ts";
import { slips } from "#lib/domain/priority.ts";
import { timer } from "#lib/domain/sessions.ts";
import { lookColor, lookIcon } from "#lib/features/icons/icons.ts";
import { toggleDone } from "#lib/features/tasks/actions.ts";
import PostponedChip from "#lib/features/tasks/PostponedChip.svelte";
import { taskUi } from "#lib/features/tasks/taskUi.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { goals } from "#lib/stores/goals.svelte.ts";
import { sessions } from "#lib/stores/sessions.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Checkbox from "#lib/ui/Checkbox.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import ListRow from "#lib/ui/ListRow.svelte";

let {
  task,
  day,
  next = false,
}: {
  task: Task;
  day: string;
  /** The first open focus task: where to start. */
  next?: boolean;
} = $props();
let done = $derived(task.status === "done");
let slipped = $derived(done ? 0 : slips(task, clock.today));
let running = $derived(sessions.isRunning({ taskId: task.id }));
let goalId = $derived(goalOf(task, tasks.byId));
let goal = $derived(goalId ? goals.byId.get(goalId) : undefined);
let ms = $derived(sessions.today({ taskId: task.id }));
let time = $derived(running ? timer(ms) : ms >= 60_000 ? duration(ms) : "");
</script>

{#snippet leading()}
  <Checkbox checked={done} label={done ? `Reopen ${task.title}` : `Complete ${task.title}`} onchange={() => toggleDone([task.id])} />
{/snippet}

{#snippet meta()}
  {#if slipped}<PostponedChip count={slipped} />
  {:else if next && !running}<span class="font-medium text-focus">Up next</span>{/if}
  {#if goal}
    {@const Icon = lookIcon(goal.icon)}
    <span class="inline-flex min-w-0 items-center gap-1 truncate"><Icon class="size-3 shrink-0" color={lookColor(goal)} strokeWidth={2} />{goal.title}</span>
  {/if}
  {#if time || task.estimateMinutes}
    <span class="whitespace-nowrap tabular-nums {running ? 'font-medium text-focus' : ''}">
      {time || '0m'}{task.estimateMinutes ? ` of ${durationLabel(task.estimateMinutes)}` : ''}
    </span>
  {/if}
{/snippet}

{#snippet trailing()}
  <span class="flex items-center gap-0.5">
    <IconButton icon={X} label="Remove {task.title} from focus" size="sm" class="opacity-0 group-hover:opacity-100 focus-visible:opacity-100 touch:hidden"
      onclick={() => tasks.setFocus(task.id, day, false)} />
    {#if next && !running}
      <Button size="sm" variant="focus" icon={Play} onclick={() => sessions.start({ taskId: task.id })}>Start</Button>
    {:else if !done}
      <IconButton icon={running ? Square : Play} label={running ? 'Stop session' : `Start ${task.title}`} pressed={running}
        class={running ? 'text-focus [&_svg]:fill-current' : ''} onclick={() => sessions.toggle({ taskId: task.id })} />
    {/if}
  </span>
{/snippet}

<ListRow data-task-id={task.id} muted={done} {leading} meta={next || slipped || goal || time || task.estimateMinutes ? meta : undefined} {trailing}
  onclick={() => taskUi.open(task.id)}>
  {task.title}
</ListRow>
