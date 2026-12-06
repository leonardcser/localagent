<script lang="ts">
import {
  describeRecurrence,
  type Freq,
  formatRule,
  parseRule,
  recurrencePresets,
} from "#lib/domain/recurrence.ts";
import Button from "#lib/ui/Button.svelte";
import Input from "#lib/ui/Input.svelte";
import OptionItem from "#lib/ui/OptionItem.svelte";
import SegmentedControl from "#lib/ui/SegmentedControl.svelte";

let {
  value,
  onchange,
}: {
  value?: string;
  /** An RRULE, or null for "does not repeat". */
  onchange: (rrule: string | null) => void;
} = $props();

let custom = $derived(
  !!value && !recurrencePresets.some((p) => p.value === value),
);
let rule = $derived(value ? parseRule(value) : null);
let interval = $state("");
let freq = $state<Freq>("MONTHLY");
$effect.pre(() => {
  interval = String(rule?.interval ?? 1);
  freq = rule?.freq ?? "MONTHLY";
});

function apply() {
  const n = Math.max(1, Math.min(99, Number.parseInt(interval, 10) || 1));
  onchange(
    formatRule({
      freq,
      interval: n,
      byDay: freq === "WEEKLY" ? (rule?.byDay ?? []) : [],
    }),
  );
}
</script>

<div class="flex w-64 flex-col">
  <OptionItem label="Does not repeat" checked={!value} onclick={() => onchange(null)} />
  {#each recurrencePresets as p (p.value)}
    <OptionItem label={p.label} checked={value === p.value} onclick={() => onchange(p.value)} />
  {/each}
  {#if custom && value}
    <OptionItem label={describeRecurrence(value)} checked disabled />
  {/if}
  <form
    class="mt-1 flex flex-col gap-2 border-t border-border px-1 pt-2"
    onsubmit={(e) => {
      e.preventDefault();
      apply();
    }}
  >
    <div class="flex items-center gap-2">
      <span class="text-sm text-fg-muted">Every</span>
      <Input bind:value={interval} size="sm" inputmode="numeric" aria-label="Interval" class="w-12" />
      <Button type="submit" size="sm" class="ml-auto">Set</Button>
    </div>
    <SegmentedControl
      label="Unit"
      size="sm"
      bind:value={freq}
      options={[
        { value: "DAILY", label: "Days" },
        { value: "WEEKLY", label: "Weeks" },
        { value: "MONTHLY", label: "Months" },
        { value: "YEARLY", label: "Years" },
      ]}
    />
  </form>
</div>
