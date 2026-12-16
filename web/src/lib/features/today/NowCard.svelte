<script lang="ts">
import CalendarClock from "@lucide/svelte/icons/calendar-clock";
import Play from "@lucide/svelte/icons/play";
import Square from "@lucide/svelte/icons/square";
import Timer from "@lucide/svelte/icons/timer";
import { clockTime } from "#lib/domain/dates.ts";
import { timer } from "#lib/domain/sessions.ts";
import { sessionLabel } from "#lib/features/sessions/label.ts";
import { sessionUi } from "#lib/features/sessions/sessionUi.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { entries } from "#lib/stores/entries.svelte.ts";
import { type SessionOwner, sessions } from "#lib/stores/sessions.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Card from "#lib/ui/Card.svelte";
import Input from "#lib/ui/Input.svelte";

let {
  idle,
  upNext,
}: {
  /** Nothing is up next: offer to start a session on anything. */
  idle: boolean;
  /** The task shown as up next, which a block for it would only repeat. */
  upNext?: string;
} = $props();

let block = $derived(
  entries.occurrences.find(
    (o) =>
      !o.startOn &&
      o.start <= clock.now &&
      clock.now < o.end &&
      !(upNext && entries.byId.get(o.entryId)?.taskId === upNext),
  ),
);
let owner = $derived.by((): SessionOwner | null => {
  if (!block) return null;
  const entry = entries.byId.get(block.entryId);
  if (entry?.taskId) return { taskId: entry.taskId };
  if (entry?.habitId) return { habitId: entry.habitId };
  return { title: block.title };
});
let running = $derived(sessions.running);
let title = $state("");

function startFree(e: Event) {
  e.preventDefault();
  void sessions.start({ title: title.trim() || undefined });
  title = "";
}
</script>

<!-- What runs, else the block on now, else a way to start when nothing is next. -->
{#if running || block || idle}
<Card as="section" aria-label="Now">
  {#if running}
    <div class="flex items-center gap-3">
      <div class="min-w-0 flex-1">
        <p class="flex items-center gap-1.5 text-sm font-medium text-focus">
          <span aria-hidden="true" class="size-2 rounded-full bg-focus animate-[pulse-dot_2s_ease-in-out_infinite]"></span>Working on
        </p>
        <button type="button" class="block max-w-full truncate text-left text-lg font-semibold hover:underline" onclick={() => sessionUi.edit(running)}>
          {sessionLabel(running)}
        </button>
      </div>
      <span class="text-2xl font-semibold tabular-nums text-focus" role="timer">{timer(sessions.now - running.startAt)}</span>
      <Button icon={Square} onclick={() => sessions.stop()}>Stop</Button>
    </div>
  {:else if block && owner}
    <div class="flex items-center gap-3">
      <div class="min-w-0 flex-1">
        <p class="flex items-center gap-1.5 text-sm font-medium text-fg-muted"><CalendarClock class="size-3.5" strokeWidth={2} />Now<span class="text-fg-subtle">· Until {clockTime(new Date(block.end))}</span></p>
        <p class="truncate text-lg font-semibold">{block.title}</p>
      </div>
      <Button icon={Play} variant="primary" onclick={() => owner && sessions.start(owner)}>Start</Button>
    </div>
  {:else}
    <form class="flex items-center gap-2" onsubmit={startFree}>
      <Input bind:value={title} icon={Timer} placeholder="What are you working on?" aria-label="Session title" class="flex-1" autocomplete="off" />
      <Button icon={Play} variant="primary" type="submit">Start</Button>
    </form>
  {/if}
</Card>
{/if}
