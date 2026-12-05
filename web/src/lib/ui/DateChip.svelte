<script lang="ts">
import Calendar from "@lucide/svelte/icons/calendar";
import { dueLabel, dueState } from "#lib/domain/dates.ts";
import { cn } from "./cn.ts";

let {
  due,
  done = false,
  class: className,
}: {
  /** Task due value: "YYYY-MM-DD" or "YYYY-MM-DDTHH:MM". */
  due: string;
  done?: boolean;
  class?: string;
} = $props();

let state = $derived(done ? "future" : dueState(due));
</script>

<span
  class={cn(
    "inline-flex items-center gap-1 whitespace-nowrap text-sm tabular-nums",
    state === "overdue" ? "text-danger" : state === "today" ? "text-accent" : "text-fg-subtle",
    className,
  )}
>
  <Calendar class="size-3 touch:size-3.5" strokeWidth={2} />
  {dueLabel(due)}
</span>
