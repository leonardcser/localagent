<script lang="ts">
import { reminderOptions, toggleReminder } from "#lib/domain/reminders.ts";
import OptionItem from "#lib/ui/OptionItem.svelte";

let {
  due,
  value,
  onchange,
}: {
  /** The local due value; a time offers offsets in minutes. */
  due: string;
  /** Minutes before. */
  value: number[];
  onchange: (reminders: number[]) => void;
} = $props();
</script>

<div class="flex w-56 flex-col">
  {#each reminderOptions(due) as o (o.minutes)}
    <OptionItem
      label={o.label}
      checked={value.includes(o.minutes)}
      onclick={() => onchange(toggleReminder(value, o.minutes))}
    />
  {/each}
  <p class="px-2 pt-1.5 pb-0.5 text-sm text-fg-subtle">Sent as a notification on your devices.</p>
</div>
