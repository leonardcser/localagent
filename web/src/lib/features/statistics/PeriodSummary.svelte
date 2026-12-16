<script lang="ts">
import ArrowUpRight from "@lucide/svelte/icons/arrow-up-right";
import { duration } from "#lib/domain/dates.ts";
import { keptRate, type Statistics } from "#lib/domain/statistics.ts";

let {
  data,
  previous,
  target,
}: { data: Statistics; previous: Statistics; target: number } = $props();

function fraction(done: number, total: number) {
  return total ? `${done}/${total}` : "-";
}

function percent(s: Statistics) {
  const rate = keptRate(s.total);
  return rate === null ? "-" : `${rate}%`;
}

/** A row reads a value and, optionally, its exact counts for the tooltip. */
type Stat = [
  label: string,
  read: (s: Statistics) => number | string,
  detail?: (s: Statistics) => string,
];
let groups = $derived<{ title: string; href: string; stats: Stat[] }[]>([
  {
    title: "Tasks",
    href: "/review/logbook",
    stats: [
      ["Created", (s) => s.created],
      ["Completed", (s) => s.total.completed],
      [
        "Commitments kept",
        percent,
        (s) => `${s.total.kept} of ${s.total.kept + s.total.broken} kept`,
      ],
      ["Days won", (s) => s.daysWon],
      ["Focus tasks done", (s) => fraction(s.total.focusDone, s.total.focus)],
      ["Postponed", (s) => s.postponed],
      ["Deadlines met", (s) => fraction(s.deadlinesMet, s.deadlines)],
      ["Days with completions", (s) => s.completionDays],
    ],
  },
  {
    title: "Habits",
    href: "/habits",
    stats: [
      ["Daily check-ins", (s) => fraction(s.total.done, s.total.due)],
      [`Days at ${target}% goal`, (s) => fraction(s.wins, s.tracked)],
      ["Perfect days", (s) => s.perfect],
      ["Weekly check-ins", (s) => s.weekly],
    ],
  },
  {
    title: "Scheduled time",
    href: "/calendar",
    stats: [
      ["Events and blocks", (s) => s.count],
      ["Events", (s) => duration(s.eventTime)],
      ["For tasks", (s) => duration(s.taskTime)],
      ["For habits", (s) => duration(s.habitTime)],
      [
        "Average duration",
        (s) => (s.count ? duration(s.total.scheduled / s.count) : "-"),
      ],
    ],
  },
]);
</script>

<div class="grid gap-x-10 gap-y-6 md:grid-cols-3">
  {#each groups as group}
    <section aria-label={group.title} class="min-w-0">
      <div class="flex h-ctl-md items-end justify-between gap-2 pb-1.5 text-xs text-fg-subtle">
        <a href={group.href} class="inline-flex items-center gap-1 text-sm font-medium text-fg hover:text-accent">{group.title}<ArrowUpRight class="size-3.5 text-fg-subtle" /></a>
        <span class="flex gap-3"><span class="w-14 text-right">This</span><span class="w-14 text-right">Before</span></span>
      </div>
      <dl class="text-sm tabular-nums">
        {#each group.stats as [label, read, detail]}
          <div class="flex items-center justify-between gap-2 border-t border-border py-1.5">
            <dt class="min-w-0 truncate text-fg-muted">{label}</dt>
            <dd class="flex shrink-0 gap-3"><span class="w-14 text-right font-medium" title={detail?.(data)}>{read(data)}</span><span class="w-14 text-right text-fg-subtle" title={detail?.(previous)}>{read(previous)}</span></dd>
          </div>
        {/each}
      </dl>
    </section>
  {/each}
</div>
