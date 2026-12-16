<script lang="ts">
import type { Goal } from "#lib/api/types.ts";
import { horizonLabels, periodLabel } from "#lib/domain/goals.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { goals as store } from "#lib/stores/goals.svelte.ts";
import Select from "#lib/ui/Select.svelte";

let {
  value = $bindable(),
  goals = store.active,
  none = "No goal",
  onchange,
  class: className,
}: {
  /** The goal's id; "" for none. */
  value: string;
  /** The goals to choose from: active ones unless given. */
  goals?: Goal[];
  none?: string;
  onchange?: (id: string) => void;
  class?: string;
} = $props();
// The chosen goal stays listed even when it is no longer active.
let chosen = $derived(value ? store.byId.get(value) : undefined);
let list = $derived(
  chosen && !goals.some((g) => g.id === chosen.id) ? [...goals, chosen] : goals,
);
</script>

<Select bind:value class={className} onchange={() => onchange?.(value)}>
  <option value="">{none}</option>
  {#each list as g (g.id)}
    <option value={g.id}>{g.title} · {g.horizon === 'custom' ? horizonLabels.custom : periodLabel(g.horizon, g.startOn, g.endOn, clock.today)}</option>
  {/each}
</Select>
