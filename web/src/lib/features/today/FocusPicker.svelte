<script lang="ts">
import Search from "@lucide/svelte/icons/search";
import Focus from "@lucide/svelte/icons/focus";
import type { Task } from "#lib/api/types.ts";
import { addDays, dueLabel } from "#lib/domain/dates.ts";
import { focusCandidates, focusOn, maxFocus } from "#lib/domain/day.ts";
import { slips } from "#lib/domain/priority.ts";
import { isOpen, searchTasks } from "#lib/domain/taskQuery.ts";
import { dueOf } from "#lib/domain/taskDates.ts";
import PostponedChip from "#lib/features/tasks/PostponedChip.svelte";
import { clock } from "#lib/stores/clock.svelte.ts";
import { tags } from "#lib/stores/tags.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import { cn } from "#lib/ui/cn.ts";
import Input from "#lib/ui/Input.svelte";

let { day }: { day: string } = $props();
let query = $state("");
let picked = $derived(focusOn(tasks.all, day));
let full = $derived(picked.length >= maxFocus);
// What was picked stays in place while picking, so rows don't jump.
let suggested = $derived(focusCandidates(tasks.all, day));
let list = $derived.by((): Task[] => {
  const q = query.trim();
  if (q)
    return searchTasks(tasks.all, q, 8, (id) => tags.path(id)).filter(isOpen);
  const ids = new Set(picked.map((t) => t.id));
  return [...picked, ...suggested.filter((t) => !ids.has(t.id))];
});
let before = $derived(addDays(day, -1));
let carriedLabel = $derived(
  before === clock.today ? "From today" : "From yesterday",
);
const carried = (t: Task) => !t.focus.includes(day) && t.focus.includes(before);
/** Yesterday's focus alone isn't counted out: its label tells, until picked. */
const postponed = (t: Task) => {
  const count = slips(t, clock.today);
  const onlyYesterday =
    count === 1 && before < clock.today && t.focus.includes(before);
  return onlyYesterday ? 0 : count;
};
</script>

<div class="flex flex-col gap-2">
  <Input bind:value={query} icon={Search} placeholder="Find any task" aria-label="Find a task to focus on" autocomplete="off" />
  {#if list.length}
    <ul class="flex flex-col gap-px" aria-label="Focus candidates">
      {#each list as t (t.id)}
        {@const on = t.focus.includes(day)}
        {@const due = dueOf(t)}
        {@const slipped = postponed(t)}
        <li>
          <button type="button" aria-pressed={on} disabled={!on && full}
            onclick={() => tasks.setFocus(t.id, day, !on)}
            class={cn("flex min-h-row w-full items-center gap-3 rounded-md px-2 text-left transition-colors disabled:opacity-45",
              on ? "bg-focus/12" : "enabled:hover:bg-hover")}>
            <Focus class="size-4 shrink-0 {on ? 'text-focus' : 'text-fg-subtle'}" strokeWidth={2} />
            <span class="flex min-w-0 flex-1 flex-col items-start gap-1 py-1.5 md:flex-row md:items-center md:gap-2 md:py-0">
              <span class="max-w-full truncate">{t.title}</span>
              {#if slipped}<PostponedChip count={slipped} />{/if}
            </span>
            {#if carried(t)}<span class="shrink-0 text-sm text-fg-muted">{carriedLabel}</span>
            {:else if due}<span class="shrink-0 text-sm text-fg-muted">{dueLabel(due, clock.today)}</span>{/if}
          </button>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="px-2 py-3 text-sm text-fg-muted">{query ? 'No open task matches.' : 'Nothing due. Search for any task above.'}</p>
  {/if}
  <p class="px-2 text-sm text-fg-muted tabular-nums" role="status">{picked.length} of {maxFocus} picked{full ? ' · the day is full' : ''}</p>
</div>
