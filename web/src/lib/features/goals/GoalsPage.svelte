<script lang="ts">
import ChevronLeft from "@lucide/svelte/icons/chevron-left";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import GoalIcon from "@lucide/svelte/icons/goal";
import Plus from "@lucide/svelte/icons/plus";
import { onMount } from "svelte";
import { flip } from "svelte/animate";
import type { Goal, Horizon } from "#lib/api/types.ts";
import {
  ended,
  horizonLabels,
  horizons,
  period,
  periodLabel,
  shiftPeriod,
} from "#lib/domain/goals.ts";
import { byRank } from "#lib/domain/ordering.ts";
import { provideNewItem } from "#lib/features/shell/shortcuts.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { goals } from "#lib/stores/goals.svelte.ts";
import { habits } from "#lib/stores/habits.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import EmptyPrompt from "#lib/ui/EmptyPrompt.svelte";
import EmptyState from "#lib/ui/EmptyState.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import ListSection from "#lib/ui/ListSection.svelte";
import List from "#lib/ui/List.svelte";
import Page from "#lib/ui/Page.svelte";
import Select from "#lib/ui/Select.svelte";
import GoalRow from "./GoalRow.svelte";
import { goalUi } from "./goalUi.svelte.ts";
import GoalReview from "./GoalReview.svelte";

type View = "overview" | Horizon;
let view = $state<View>("overview");
let offset = $state(0);
let today = $derived(clock.today);

let shown = $derived(
  goals.list.filter((g) => g.status !== "dropped" || view !== "overview"),
);

/** The current period of each horizon with its goals, longest first. */
let overview = $derived(
  horizons.map((h) => {
    if (h === "custom")
      return {
        horizon: h,
        title: "Custom",
        startOn: today,
        goals: shown
          .filter((g) => g.horizon === "custom" && g.endOn > today)
          .sort(byRank),
      };
    const p = period(h, today);
    return {
      horizon: h,
      title: `${horizonLabels[h]} · ${periodLabel(h, p.startOn, p.endOn, today)}`,
      startOn: p.startOn,
      goals: shown
        .filter((g) => g.horizon === h && g.startOn === p.startOn)
        .sort(byRank),
    };
  }),
);

let span = $derived(
  view === "overview" || view === "custom"
    ? null
    : shiftPeriod(view, period(view, today).startOn, offset),
);
let periodGoals = $derived(
  view === "custom"
    ? shown
        .filter((g) => g.horizon === "custom")
        .sort((a, b) => a.endOn.localeCompare(b.endOn))
    : span
      ? shown
          .filter((g) => g.horizon === view && g.startOn === span.startOn)
          .sort(byRank)
      : [],
);
let activeHere = $derived(
  periodGoals.filter((g) => g.status === "active").length,
);
let toClose = $derived(ended(goals.list, today));

function addHere() {
  if (view === "overview") goalUi.add({ horizon: "week" });
  else goalUi.add({ horizon: view, startOn: span?.startOn });
}

onMount(() => {
  void goals.load();
  void habits.load();
  return provideNewItem("New goal", addHere);
});
</script>

<svelte:head><title>Goals · localagent</title></svelte:head>

{#snippet rows(label: string, list: Goal[])}
  <List {label}>
    {#each list as g (g.id)}<div role="listitem" animate:flip={{ duration: 200 }}><GoalRow goal={g} /></div>{/each}
  </List>
{/snippet}

<Page title="Goals" empty={goals.loaded && !goals.list.length}>
  {#snippet actions()}
    {#if goals.list.length}
      <Select size="sm" aria-label="Goals view" class="w-32" bind:value={() => view, (v) => { view = v as View; offset = 0; }}>
        <option value="overview">Overview</option>
        {#each horizons as h (h)}<option value={h}>{horizonLabels[h]}</option>{/each}
      </Select>
    {/if}
    <IconButton icon={Plus} label="New goal" shortcut="n" onclick={addHere} />
  {/snippet}

  {#if !goals.loaded}
    <p class="px-gutter text-fg-muted" role="status">Loading goals…</p>
  {:else if !goals.list.length}
    <EmptyState icon={GoalIcon} title="Set your first goal" description="Pick one thing for this week or month. Link tasks and habits to see effort and results side by side.">
      <Button variant="primary" icon={Plus} onclick={() => goalUi.add({ horizon: 'week' })}>Add a goal</Button>
    </EmptyState>
  {:else}
    <GoalReview list={toClose} />

    {#if view === 'overview'}
      {#each overview as o (o.horizon)}
        {#if o.goals.length}
          <ListSection title={o.title} count={o.goals.length}>
            {#snippet actions()}
              {#if o.horizon !== 'custom'}<Button size="sm" variant="ghost" icon={Plus} onclick={() => goalUi.add({ horizon: o.horizon, startOn: o.startOn })}>Add</Button>{/if}
            {/snippet}
            {@render rows(o.title, o.goals)}
          </ListSection>
        {:else if o.horizon === 'week' || o.horizon === 'month'}
          <div class="px-gutter">
            <EmptyPrompt label="No goal for this {o.horizon} yet" action="Set one" tone="goal" onclick={() => goalUi.add({ horizon: o.horizon, startOn: o.startOn })} />
          </div>
        {/if}
      {/each}
    {:else}
      {#if span && view !== 'custom'}
        <div class="flex items-center gap-1 px-gutter">
          <IconButton icon={ChevronLeft} label="Previous {view}" onclick={() => offset--} />
          <h2 class="min-w-40 text-center font-semibold" aria-live="polite">{periodLabel(view, span.startOn, span.endOn, today)}</h2>
          <IconButton icon={ChevronRight} label="Next {view}" onclick={() => offset++} />
          {#if offset}<Button size="sm" variant="ghost" onclick={() => (offset = 0)}>Current</Button>{/if}
          <Button size="sm" icon={Plus} class="ml-auto" onclick={addHere}>Add</Button>
        </div>
      {/if}
      {#if activeHere > 3}
        <p class="px-gutter text-sm text-fg-muted">{activeHere} goals at once. Three is plenty: the fewer, the more each one gets done.</p>
      {/if}
      {#if periodGoals.length}
        {@render rows("Goals", periodGoals)}
      {:else}
        <EmptyState icon={GoalIcon} title="No goals here" description={view === 'custom' ? 'Custom goals run between dates you pick.' : 'Plan this period with one to three goals.'}>
          <Button icon={Plus} onclick={addHere}>Add a goal</Button>
        </EmptyState>
      {/if}
    {/if}
  {/if}
</Page>


