<script lang="ts">
import type { Goal } from "#lib/api/types.ts";
import {
  horizonLabels,
  progress,
  progressLabel,
  winShare,
} from "#lib/domain/goals.ts";
import IconBadge from "#lib/features/icons/IconBadge.svelte";
import { goals } from "#lib/stores/goals.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import List from "#lib/ui/List.svelte";
import ListSection from "#lib/ui/ListSection.svelte";

let { list }: { list: Goal[] } = $props();
</script>

<!-- Goals whose period is over: each gets a verdict, none lingers. -->
{#if list.length}
  <ListSection title={list.length === 1 ? 'A goal ended' : `${list.length} goals ended`} tone="accent">
    {#snippet actions()}<span class="text-sm text-fg-muted">Close each one</span>{/snippet}
    <List label="Goals to close">
      {#each list as g (g.id)}
        {@const p = progress(g, tasks.all)}
        {@const reached = p.share >= winShare(g)}
        <div role="listitem" class="flex flex-wrap items-center gap-x-3 gap-y-1 rounded-lg px-2 py-2">
          <div class="flex min-w-0 flex-[1_1_16rem] items-center gap-3">
            <IconBadge look={g} />
            <span class="min-w-0">
              <span class="block truncate font-medium">{g.title}</span>
              <span class="block text-sm text-fg-muted tabular-nums">{progressLabel(g, p)}{reached ? ' · reached' : ''}</span>
            </span>
          </div>
          <div class="flex gap-1.5 max-sm:pl-13">
            <Button size="sm" variant={reached ? 'primary' : 'secondary'} onclick={() => goals.update(g.id, { status: 'achieved' })}>Achieved</Button>
            {#if g.horizon !== 'custom'}
              <Button size="sm" onclick={() => goals.next(g.id)}>Next {horizonLabels[g.horizon].toLowerCase()}</Button>
            {/if}
            <Button size="sm" variant="ghost" onclick={() => goals.update(g.id, { status: 'dropped' })}>Drop</Button>
          </div>
        </div>
      {/each}
    </List>
  </ListSection>
{/if}
