<script lang="ts">
import { displayPath } from "#lib/domain/tags.ts";
import { tags } from "#lib/stores/tags.svelte.ts";
import Field from "#lib/ui/Field.svelte";
import Select from "#lib/ui/Select.svelte";

let {
  value = $bindable(),
}: {
  /** The area's tag id, or "" for none. */
  value: string;
} = $props();

let areas = $derived(
  tags.all
    .map((t) => ({ id: t.id, label: displayPath(tags.path(t.id)) }))
    .sort((a, b) => a.label.localeCompare(b.label)),
);
</script>

{#if areas.length}
  <Field label="Area">
    <Select bind:value>
      <option value="">No area</option>
      {#each areas as a (a.id)}<option value={a.id}>{a.label}</option>{/each}
    </Select>
  </Field>
{/if}
