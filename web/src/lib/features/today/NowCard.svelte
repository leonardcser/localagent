<script lang="ts">
import CalendarClock from "@lucide/svelte/icons/calendar-clock";
import Pause from "@lucide/svelte/icons/pause";
import Play from "@lucide/svelte/icons/play";
import Square from "@lucide/svelte/icons/square";
import { clockTime } from "#lib/domain/dates.ts";
import { type SessionOwner, timer } from "#lib/domain/sessions.ts";
import { sessionLabel } from "#lib/features/sessions/label.ts";
import { sessionUi } from "#lib/features/sessions/sessionUi.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { entries } from "#lib/stores/entries.svelte.ts";
import { sessions } from "#lib/stores/sessions.svelte.ts";
import { cn } from "#lib/ui/cn.ts";
import IconButton from "#lib/ui/IconButton.svelte";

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
let working = $derived(sessions.current);
let title = $state("");

const round = "rounded-full [&_svg]:fill-current";
const filled = "bg-focus text-bg hover:bg-focus/90 hover:text-bg";

function startFree(e: Event) {
  e.preventDefault();
  void sessions.start({ title: title.trim() || undefined });
  title = "";
}
</script>

<!-- What runs or is paused, else the block on now, else a way to start when
     nothing is next. The timer counts the day's time on it, across pauses. -->
{#if working || (block && owner) || idle}
  <section aria-label={working ? (running ? "Working on" : "Paused") : "Now"}
    class={cn("flex items-center gap-2 rounded-xl py-3 pr-3 pl-5 has-[input:focus-visible]:ring-2 has-[input:focus-visible]:ring-accent/50", running ? "bg-focus/14" : "bg-fill/60")}>
    {#if working}
      <div class="min-w-0 flex-1 py-1">
        {#if running}
          <button type="button" class="block max-w-full truncate text-left font-medium hover:underline" onclick={() => sessionUi.edit(running)}>{sessionLabel(running)}</button>
        {:else}
          <p class="truncate font-medium">{sessionLabel(working)}</p>
        {/if}
        <p class="flex items-baseline gap-2 {running ? 'text-focus' : 'text-fg-muted'}">
          <span class="text-2xl font-semibold tabular-nums" role="timer">{timer(sessions.today(working))}</span>
          {#if !running}<span class="text-sm">Paused</span>{/if}
        </p>
      </div>
      {#if running}
        <IconButton icon={Pause} label="Pause" size="lg" class="{round} text-focus hover:bg-focus/14 hover:text-focus" onclick={() => sessions.pause()} />
        <IconButton icon={Square} label="Stop" size="lg" class="{round} {filled}" onclick={() => sessions.stop()} />
      {:else}
        <IconButton icon={Square} label="Stop" size="lg" class={round} onclick={() => sessions.stop()} />
        <IconButton icon={Play} label="Resume" size="lg" class="{round} {filled}" onclick={() => sessions.resume()} />
      {/if}
    {:else if block && owner}
      <div class="min-w-0 flex-1 py-1">
        <p class="truncate font-medium">{block.title}</p>
        <p class="flex items-center gap-1.5 text-sm text-fg-muted"><CalendarClock class="size-3.5" strokeWidth={2} />Until {clockTime(new Date(block.end))}</p>
      </div>
      <IconButton icon={Play} label="Start {block.title}" size="lg" class="{round} {filled}" onclick={() => owner && sessions.start(owner)} />
    {:else}
      <form class="contents" onsubmit={startFree}>
        <input bind:value={title} placeholder="What are you working on?" aria-label="Session title" autocomplete="off"
          class="h-ctl-lg min-w-0 flex-1 rounded-md bg-transparent text-base font-medium outline-none placeholder:font-normal placeholder:text-fg-subtle" />
        <IconButton icon={Play} label="Start" type="submit" size="lg" class="{round} {filled}" />
      </form>
    {/if}
  </section>
{/if}
