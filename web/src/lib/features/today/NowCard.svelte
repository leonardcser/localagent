<script lang="ts">
import CalendarClock from "@lucide/svelte/icons/calendar-clock";
import Pause from "@lucide/svelte/icons/pause";
import Play from "@lucide/svelte/icons/play";
import Square from "@lucide/svelte/icons/square";
import Timer from "@lucide/svelte/icons/timer";
import { clockTime } from "#lib/domain/dates.ts";
import { type SessionOwner, timer } from "#lib/domain/sessions.ts";
import { sessionLabel } from "#lib/features/sessions/label.ts";
import { sessionUi } from "#lib/features/sessions/sessionUi.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { entries } from "#lib/stores/entries.svelte.ts";
import { sessions } from "#lib/stores/sessions.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import { cn } from "#lib/ui/cn.ts";
import IconButton from "#lib/ui/IconButton.svelte";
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
{#if working || block || idle}
<section aria-label={working ? (running ? "Working on" : "Paused") : "Now"} class={cn("rounded-xl py-4 pr-4 pl-5", working ? "bg-focus/14" : "bg-fill/60")}>
  {#if working}
    <div class="flex items-center gap-2">
      <div class="min-w-0 flex-1">
        {#if running}
          <button type="button" class="line-clamp-2 max-w-full text-left font-medium [overflow-wrap:anywhere] hover:underline" onclick={() => sessionUi.edit(running)}>
            {sessionLabel(running)}
          </button>
        {:else}
          <p class="line-clamp-2 font-medium [overflow-wrap:anywhere]">{sessionLabel(working)}</p>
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
    </div>
  {:else if block && owner}
    <div class="flex items-center gap-3">
      <div class="min-w-0 flex-1">
        <p class="flex items-center gap-1.5 text-sm font-medium text-fg-muted"><CalendarClock class="size-3.5" strokeWidth={2} />Now<span class="text-fg-subtle">· Until {clockTime(new Date(block.end))}</span></p>
        <p class="truncate text-lg font-semibold">{block.title}</p>
      </div>
      <Button icon={Play} variant="focus" class="rounded-full font-semibold [&_svg]:fill-current" onclick={() => owner && sessions.start(owner)}>Start</Button>
    </div>
  {:else}
    <form class="flex items-center gap-2" onsubmit={startFree}>
      <Input bind:value={title} icon={Timer} placeholder="What are you working on?" aria-label="Session title" class="flex-1" autocomplete="off" />
      <Button icon={Play} variant="focus" type="submit" class="rounded-full font-semibold [&_svg]:fill-current">Start</Button>
    </form>
  {/if}
</section>
{/if}
