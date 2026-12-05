<script lang="ts">
import CalendarDays from "@lucide/svelte/icons/calendar-days";
import { goto } from "$app/navigation";
import type { Task } from "#lib/api/types.ts";
import { dayHeading, daysBetween, parseDay } from "#lib/domain/dates.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Checkbox from "#lib/ui/Checkbox.svelte";
import EmptyState from "#lib/ui/EmptyState.svelte";
import List from "#lib/ui/List.svelte";
import ListRow from "#lib/ui/ListRow.svelte";
import ListSection from "#lib/ui/ListSection.svelte";
import Page from "#lib/ui/Page.svelte";
import Skeleton from "#lib/ui/Skeleton.svelte";
import Tag from "#lib/ui/Tag.svelte";

// The coming two weeks day by day, later dates by month.
let groups = $derived.by(() => {
  const out: { key: string; title: string; tasks: Task[] }[] = [];
  for (const { day, tasks: list } of tasks.upcoming) {
    if (daysBetween(tasks.today, day) <= 14) {
      out.push({ key: day, title: dayHeading(day, tasks.today), tasks: list });
      continue;
    }
    const month = day.slice(0, 7);
    const last = out.at(-1);
    if (last?.key === month) last.tasks.push(...list);
    else
      out.push({
        key: month,
        title: parseDay(day).toLocaleDateString("en-GB", {
          month: "long",
          year: "numeric",
        }),
        tasks: [...list],
      });
  }
  return out;
});
</script>

<Page title="Upcoming">
  {#if !tasks.loaded}
    <div class="flex flex-col gap-3 px-gutter pt-4">
      {#each [60, 44, 52] as w}<Skeleton class="h-4" style="width:{w}%" />{/each}
    </div>
  {:else if groups.length === 0}
    <EmptyState icon={CalendarDays} title="Nothing scheduled" description="Tasks with a due date after today show up here." />
  {:else}
    {#each groups as group (group.key)}
      <ListSection title={group.title} count={group.tasks.length}>
        <List label={group.title}>
          {#each group.tasks as task (task.id)}
            <ListRow onclick={() => goto(`/anytime?select=${encodeURIComponent(task.id)}`)}>
              {#snippet leading()}
                <Checkbox checked={false} label="Complete {task.title}" onchange={() => tasks.complete(task.id)} />
              {/snippet}
              {task.title}
              {#snippet trailing()}
                {#each task.tags ?? [] as tag (tag)}<Tag {tag} />{/each}
              {/snippet}
            </ListRow>
          {/each}
        </List>
      </ListSection>
    {/each}
  {/if}
</Page>
