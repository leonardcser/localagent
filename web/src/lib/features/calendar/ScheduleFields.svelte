<script lang="ts">
import Clock from "@lucide/svelte/icons/clock";
import X from "@lucide/svelte/icons/x";
import { tick } from "svelte";
import Button from "#lib/ui/Button.svelte";
import Checkbox from "#lib/ui/Checkbox.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import Input from "#lib/ui/Input.svelte";
import type { Schedule } from "./draft.svelte.ts";

let {
  schedule,
  kind,
  onchange,
}: {
  schedule: Schedule;
  /** A task has a due day and maybe a time; a block is always timed. */
  kind: "event" | "task" | "block";
  onchange?: () => void;
} = $props();
let start = $state<HTMLInputElement>();

async function setTimed(timed: boolean) {
  schedule.allDay = !timed;
  onchange?.();
  if (!timed) return;
  await tick();
  start?.focus();
}
</script>

<div class="grid grid-cols-[4.5rem_minmax(0,1fr)] items-center gap-x-3 gap-y-3 text-sm text-fg-muted">
  {#if kind === "event"}
    <span>All day</span>
    <Checkbox checked={schedule.allDay} label="All day" onchange={(on) => setTimed(!on)} />
  {/if}
  {#if kind === "event" && schedule.allDay}
    <span>Starts</span>
    <Input type="date" bind:value={schedule.day} aria-label="First day" required {onchange} />
    <span>Ends</span>
    <Input type="date" bind:value={schedule.lastDay} min={schedule.day} aria-label="Last day" {onchange} />
  {:else}
    <span>{kind === "task" ? "Due" : "Date"}</span>
    <Input type="date" bind:value={schedule.day} aria-label="Date" required {onchange} />
    <span>Time</span>
    {#if kind === "task" && schedule.allDay}
      <Button class="justify-self-start" icon={Clock} onclick={() => setTimed(true)}>Add time</Button>
    {:else}
      <div class="flex min-w-0 items-center gap-1.5 max-[360px]:[&_input::-webkit-calendar-picker-indicator]:hidden">
        <Input type="time" bind:ref={start} bind:value={schedule.from} class="flex-1 px-1.5" aria-label={kind === "task" ? "Due time" : "Start"} required {onchange} />
        {#if kind === "task"}
          <IconButton icon={X} label="Remove time" onclick={() => setTimed(false)} />
        {:else}
          <span class="text-fg-subtle">–</span>
          <Input type="time" bind:value={schedule.to} class="flex-1 px-1.5" aria-label="End" required {onchange} />
        {/if}
      </div>
      {#if kind !== "task" && schedule.overnight}
        <span class="col-start-2 -mt-1 text-right text-xs">Ends the next day</span>
      {/if}
    {/if}
  {/if}
</div>
