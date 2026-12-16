<script lang="ts">
import Plus from "@lucide/svelte/icons/plus";
import { goto } from "$app/navigation";
import { atMinutes } from "#lib/domain/calendar.ts";
import { clockTime, duration } from "#lib/domain/dates.ts";
import { blocked, spent } from "#lib/domain/sessions.ts";
import { calendar } from "#lib/features/calendar/calendar.svelte.ts";
import { sessionLabel } from "#lib/features/sessions/label.ts";
import { sessionUi } from "#lib/features/sessions/sessionUi.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { entries } from "#lib/stores/entries.svelte.ts";
import { sessions } from "#lib/stores/sessions.svelte.ts";
import Button from "#lib/ui/Button.svelte";

let { day }: { day: string } = $props();
let { from, to } = $derived(clock.span(day));
let now = $derived(sessions.time);

let blocks = $derived(
  entries.occurrences.filter(
    (o) => !o.startOn && o.end > from && o.start < to && o.end > o.start,
  ),
);
let worked = $derived(
  sessions.list.filter((s) => (s.endAt ?? now) > from && s.startAt < to),
);
// The hours shown: the waking day, stretched to whatever is on it and, on
// the day itself, to now, past midnight until the day ends.
let span = $derived.by(() => {
  const hour = 3_600_000;
  let start = atMinutes(day, 7 * 60);
  let end = atMinutes(day, 22 * 60);
  for (const x of [
    ...blocks.map((o) => [o.start, o.end]),
    ...worked.map((s) => [s.startAt, s.endAt ?? now]),
    ...(day === clock.today ? [[now, now]] : []),
  ]) {
    start = Math.min(start, Math.floor(Math.max(from, x[0]) / hour) * hour);
    end = Math.max(end, Math.ceil(Math.min(to, x[1]) / hour) * hour);
  }
  return { start, end };
});
const pct = (ms: number) =>
  `${(100 * (Math.min(span.end, Math.max(span.start, ms)) - span.start)) / (span.end - span.start)}%`;
const width = (a: number, b: number) => `max(3px, calc(${pct(b)} - ${pct(a)}))`;
let ticks = $derived.by(() => {
  const out: number[] = [];
  for (let t = span.start; t <= span.end; t += 3 * 3_600_000) out.push(t);
  return out;
});
let planned = $derived(blocked(blocks, from, to));
let actual = $derived(spent(worked, from, to, now));
/** Whether a bar is wide enough to name what it is. */
const roomy = (a: number, b: number) =>
  (Math.min(b, span.end) - Math.max(a, span.start)) / (span.end - span.start) >
  0.06;

async function openBlock(entryId: string, recurrenceId?: string) {
  calendar.anchor = day;
  await goto("/calendar");
  calendar.selectEntry({ entryId, recurrenceId });
}
</script>

<!-- The day at a glance: planned blocks above, time actually worked below. -->
<section aria-label="Day" class="flex flex-col gap-2">
  <div class="flex items-baseline justify-between gap-2 text-sm">
    <span class="text-fg-muted">
      {#if planned || actual}
        <strong class="font-semibold text-fg tabular-nums">{duration(actual)}</strong> worked{planned ? ` · ${duration(planned)} planned` : ""}
      {:else}No blocks or sessions yet{/if}
    </span>
    <Button size="sm" variant="ghost" icon={Plus} onclick={() => sessionUi.log()}>Log time</Button>
  </div>
  <div class="relative h-14 rounded-lg bg-fill/60 shadow-[inset_0_0_0_1px_var(--color-border)]">
    {#each ticks as t (t)}
      <span class="absolute inset-y-0 w-px bg-border" style:left={pct(t)}></span>
    {/each}
    {#each blocks as o (o.entryId + (o.recurrenceId ?? ''))}
      <button type="button" class="absolute top-1.5 h-5 truncate rounded-sm bg-accent/18 px-1 text-left text-[0.6875rem] leading-5 font-medium text-accent hover:bg-accent/26"
        style:left={pct(o.start)} style:width={width(o.start, o.end)}
        title="{o.title} · {clockTime(new Date(o.start))} - {clockTime(new Date(o.end))}" aria-label="Block: {o.title}, {clockTime(new Date(o.start))} to {clockTime(new Date(o.end))}"
        onclick={() => openBlock(o.entryId, o.recurrenceId)}>{roomy(o.start, o.end) ? o.title : ''}</button>
    {/each}
    {#each worked as s (s.id)}
      {@const end = s.endAt ?? now}
      <button type="button" class="absolute bottom-1.5 h-5 truncate rounded-sm bg-focus/80 px-1 text-left text-[0.6875rem] leading-5 font-medium text-bg hover:bg-focus {s.endAt ? '' : 'animate-[pulse-dot_2s_ease-in-out_infinite]'}"
        style:left={pct(s.startAt)} style:width={width(s.startAt, end)}
        title="{sessionLabel(s)} · {clockTime(new Date(s.startAt))} - {s.endAt ? clockTime(new Date(s.endAt)) : 'now'}" aria-label="Session: {sessionLabel(s)}, {clockTime(new Date(s.startAt))} to {s.endAt ? clockTime(new Date(s.endAt)) : 'now'}"
        onclick={() => sessionUi.edit(s)}>{roomy(s.startAt, end) ? sessionLabel(s) : ''}</button>
    {/each}
    {#if day === clock.today && now >= span.start && now <= span.end}
      <span aria-hidden="true" class="absolute -inset-y-1 w-0.5 -translate-x-1/2 rounded-full bg-danger" style:left={pct(now)}></span>
    {/if}
  </div>
  <div class="relative h-4 text-xs text-fg-subtle tabular-nums" aria-hidden="true">
    {#each ticks as t, i (t)}
      <span class="absolute {i === 0 ? '' : i === ticks.length - 1 ? '-translate-x-full' : '-translate-x-1/2'}" style:left={pct(t)}>{clockTime(new Date(t))}</span>
    {/each}
  </div>
</section>
