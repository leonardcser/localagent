<script lang="ts">
import Calendar from "@lucide/svelte/icons/calendar";
import Hourglass from "@lucide/svelte/icons/hourglass";
import { dueLabel, dueState } from "#lib/domain/dates.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { cn } from "./cn.ts";

let {
  due,
  deadline = false,
  done = false,
  class: className,
}: {
  /** Task due value: "YYYY-MM-DD" or "YYYY-MM-DDTHH:MM". */
  due: string;
  /** The day is a deadline: urgent from its day on, not only after. */
  deadline?: boolean;
  done?: boolean;
  class?: string;
} = $props();

let state = $derived(done ? "future" : dueState(due, clock.today));
let tone = $derived(
  state === "overdue" || (deadline && state === "today")
    ? "text-danger"
    : state === "today"
      ? "text-accent"
      : deadline
        ? "text-fg-muted"
        : "text-fg-subtle",
);
</script>

<span class={cn("inline-flex items-center gap-1 whitespace-nowrap text-sm tabular-nums", tone, className)}>
  {#if deadline}
    <Hourglass class="size-3 touch:size-3.5" strokeWidth={2} /><span class="sr-only">Deadline</span>
  {:else}
    <Calendar class="size-3 touch:size-3.5" strokeWidth={2} />
  {/if}
  {dueLabel(due, clock.today)}
</span>
