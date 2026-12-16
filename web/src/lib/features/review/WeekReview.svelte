<script lang="ts">
import Check from "@lucide/svelte/icons/check";
import ChevronLeft from "@lucide/svelte/icons/chevron-left";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import MessageCircle from "@lucide/svelte/icons/message-circle";
import Plus from "@lucide/svelte/icons/plus";
import { onMount } from "svelte";
import { atMinutes } from "#lib/domain/calendar.ts";
import { addDays, duration, parseDay } from "#lib/domain/dates.ts";
import { focusDone, focusOn } from "#lib/domain/day.ts";
import { ended, period, periodLabel, shiftPeriod } from "#lib/domain/goals.ts";
import { byRank } from "#lib/domain/ordering.ts";
import {
  accuracy,
  accuracyLabel,
  blocked,
  spent,
} from "#lib/domain/sessions.ts";
import GoalRow from "#lib/features/goals/GoalRow.svelte";
import GoalReview from "#lib/features/goals/GoalReview.svelte";
import { askAgent } from "#lib/features/goals/agent.ts";
import { goalUi } from "#lib/features/goals/goalUi.svelte.ts";
import { dayStatus } from "#lib/features/today/day.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { entries } from "#lib/stores/entries.svelte.ts";
import { goals } from "#lib/stores/goals.svelte.ts";
import { habits } from "#lib/stores/habits.svelte.ts";
import { sessions } from "#lib/stores/sessions.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import EmptyPrompt from "#lib/ui/EmptyPrompt.svelte";
import { cn } from "#lib/ui/cn.ts";
import IconButton from "#lib/ui/IconButton.svelte";
import List from "#lib/ui/List.svelte";
import ListSection from "#lib/ui/ListSection.svelte";
import Page from "#lib/ui/Page.svelte";

let today = $derived(clock.today);
let offset = $state(0);
let week = $derived(shiftPeriod("week", period("week", today).startOn, offset));
let next = $derived(shiftPeriod("week", week.startOn, 1));
let days = $derived(
  Array.from({ length: 7 }, (_, i) => addDays(week.startOn, i)),
);
let from = $derived(atMinutes(week.startOn, 0));
let to = $derived(atMinutes(week.endOn, 0));
let now = $derived(sessions.time);

// Days: won, not won, still going, or nothing to win; days ahead are blank.
let results = $derived(
  days.map((d) => {
    if (d > today) return { day: d, state: "ahead" as const };
    const s = dayStatus(d);
    if (!s.habits.total && !s.focus.total)
      return { day: d, state: "none" as const };
    // Today is still going: it only counts once won.
    if (d === today && !s.won) return { day: d, state: "open" as const };
    return {
      day: d,
      state: s.won ? ("won" as const) : ("lost" as const),
      status: s,
    };
  }),
);
let won = $derived(results.filter((r) => r.state === "won").length);
let counted = $derived(
  results.filter((r) => r.state === "won" || r.state === "lost").length,
);
let focus = $derived(
  days.flatMap((d) => focusOn(tasks.all, d).map((t) => ({ t, d }))),
);
let focusDoneCount = $derived(
  focus.filter(({ t, d }) => focusDone(t, d)).length,
);

// Goals: this week's, and the longer ones running through it.
let weekGoals = $derived(
  goals.list
    .filter(
      (g) =>
        g.horizon === "week" &&
        g.startOn === week.startOn &&
        g.status !== "dropped",
    )
    .sort(byRank),
);
let longer = $derived(
  goals.active.filter(
    (g) =>
      g.horizon !== "week" && g.startOn < week.endOn && g.endOn > week.startOn,
  ),
);
let nextGoals = $derived(
  goals.list
    .filter(
      (g) =>
        g.horizon === "week" &&
        g.startOn === next.startOn &&
        g.status !== "dropped",
    )
    .sort(byRank),
);
let toClose = $derived(
  ended(goals.list, today).filter((g) => g.endOn <= week.endOn),
);

// Time: blocks planned against sessions worked, and estimates against effort.
let planned = $derived(blocked(entries.occurrences, from, to));
let worked = $derived(spent(sessions.list, from, to, now));
let perDay = $derived(
  days.map((d) => ({
    day: d,
    worked: spent(
      sessions.list,
      atMinutes(d, 0),
      atMinutes(addDays(d, 1), 0),
      now,
    ),
  })),
);
let most = $derived(Math.max(1, ...perDay.map((d) => d.worked)));
let estimates = $derived(
  accuracy(tasks.all, from, to, (id) => sessions.taskSpent(id)),
);
const weekday = (d: string) =>
  parseDay(d).toLocaleDateString(undefined, { weekday: "narrow" });

function reviewWithAgent() {
  void askAgent(
    `Let's do my weekly review for ${periodLabel("week", week.startOn, week.endOn)} (${week.startOn} to ${addDays(week.endOn, -1)}). Look at my goals, days won, focus tasks and time worked versus planned. Ask what went well and what got in the way, then help me close this week's goals and set one to three for next week.`,
  );
}

$effect(() => {
  void sessions.cover(from, to);
  void entries.cover(from, to);
});
onMount(() => {
  void goals.load();
  void habits.load();
});
</script>

<svelte:head><title>Weekly review · localagent</title></svelte:head>

<Page title="Weekly review">
  {#snippet actions()}
    <Button icon={MessageCircle} variant="ghost" onclick={reviewWithAgent}>Review with agent</Button>
  {/snippet}

  <div class="flex items-center gap-1 px-gutter">
    <IconButton icon={ChevronLeft} label="Previous week" onclick={() => offset--} />
    <h2 class="min-w-40 text-center font-semibold" aria-live="polite">{periodLabel('week', week.startOn, week.endOn, today)}</h2>
    <IconButton icon={ChevronRight} label="Next week" disabled={offset >= 0} onclick={() => offset++} />
    {#if offset}<Button size="sm" variant="ghost" onclick={() => (offset = 0)}>This week</Button>{/if}
  </div>

  <GoalReview list={toClose} />

  <ListSection title="Days">
    {#snippet actions()}<span class="text-sm text-fg-muted tabular-nums">{counted ? `${won} of ${counted} won` : 'Nothing to win yet'}</span>{/snippet}
    <div class="grid grid-cols-7 gap-1 px-gutter pt-2" role="list" aria-label="Days of the week">
      {#each results as r (r.day)}
        <div role="listitem" class="flex flex-col items-center gap-1" aria-label="{r.day}: {r.state === 'won' ? 'won' : r.state === 'lost' ? 'not won' : r.state === 'none' ? 'nothing to win' : r.state === 'open' ? 'still going' : 'ahead'}">
          <span class="text-xs font-medium {r.day === today ? 'text-accent' : 'text-fg-muted'}">{weekday(r.day)}</span>
          <span class={cn("grid size-9 place-items-center rounded-full text-sm font-semibold tabular-nums",
            r.state === 'won' ? 'bg-habit-fill text-accent-fg' : r.state === 'lost' ? 'shadow-[inset_0_0_0_2px_var(--color-border-strong)]' : r.state === 'open' ? 'text-accent shadow-[inset_0_0_0_2px_var(--color-accent)]' : 'text-fg-subtle')}>
            {#if r.state === 'won'}<Check class="size-4" strokeWidth={3} />{:else}{Number(r.day.slice(-2))}{/if}
          </span>
        </div>
      {/each}
    </div>
    {#if focus.length}
      <p class="px-gutter pt-3 text-sm text-fg-muted"><strong class="font-semibold text-fg tabular-nums">{focusDoneCount} of {focus.length}</strong> focus tasks done</p>
    {/if}
  </ListSection>

  <ListSection title="Goals">
    {#snippet actions()}<Button size="sm" variant="ghost" icon={Plus} onclick={() => goalUi.add({ horizon: 'week', startOn: week.startOn })}>Add</Button>{/snippet}
    {#if weekGoals.length || longer.length}
      <List label="Goals">
        {#each [...weekGoals, ...longer] as g (g.id)}<div role="listitem"><GoalRow goal={g} /></div>{/each}
      </List>
    {:else}
      <p class="px-gutter pt-2 text-sm text-fg-muted">No goals ran this week.</p>
    {/if}
  </ListSection>

  <ListSection title="Time">
    <div class="flex flex-col gap-3 px-gutter pt-2">
      <p class="text-sm text-fg-muted">
        <strong class="font-semibold text-fg tabular-nums">{duration(worked)}</strong> worked{planned ? ` of ${duration(planned)} planned in blocks` : ""}
      </p>
      <div class="grid h-20 grid-cols-7 items-end gap-1" aria-hidden="true">
        {#each perDay as d (d.day)}
          <div class="flex h-full flex-col items-center justify-end gap-1">
            {#if d.worked >= 60_000}<span class="text-xs text-fg-muted tabular-nums">{duration(d.worked)}</span>{/if}
            <span class="w-full max-w-8 rounded-xs bg-focus/80" style:height="{(d.worked / most) * 70}%"></span>
          </div>
        {/each}
      </div>
      {#if estimates.ratio !== null}
        <p class="text-sm text-fg-muted">Across {estimates.items} finished task{estimates.items === 1 ? '' : 's'} with an estimate, work {accuracyLabel(estimates.ratio)}.</p>
      {/if}
    </div>
  </ListSection>

  {#if offset === 0}
    <ListSection title="Next week">
      {#snippet actions()}<Button size="sm" variant="ghost" icon={Plus} onclick={() => goalUi.add({ horizon: 'week', startOn: next.startOn })}>Add</Button>{/snippet}
      {#if nextGoals.length}
        <List label="Next week">
          {#each nextGoals as g (g.id)}<div role="listitem"><GoalRow goal={g} /></div>{/each}
        </List>
      {:else}
        <div class="px-gutter pt-2">
          <EmptyPrompt label="Set one to three goals for next week" action="Add" tone="goal" onclick={() => goalUi.add({ horizon: 'week', startOn: next.startOn })} />
        </div>
      {/if}
    </ListSection>
  {/if}
</Page>


