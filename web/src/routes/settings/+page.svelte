<script lang="ts">
import { userPrefersMode } from "mode-watcher";
import { reportError } from "#lib/api/client.ts";
import { formatMinutes } from "#lib/domain/calendar.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import Select from "#lib/ui/Select.svelte";
import { shortcuts } from "#lib/features/shell/shortcuts.svelte.ts";
import { push } from "#lib/stores/push.svelte.ts";
import { weekStart } from "#lib/stores/weekStart.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Kbd from "#lib/ui/Kbd.svelte";
import ListSection from "#lib/ui/ListSection.svelte";
import Page from "#lib/ui/Page.svelte";
import SegmentedControl from "#lib/ui/SegmentedControl.svelte";

/** Times the day can end, on the hour from midnight to 06:00. */
const dayEnds = Array.from({ length: 7 }, (_, h) => `0${h}:00`);
let dayEnd = $derived(formatMinutes(clock.dayEnd));
async function changeDayEnd(at: string) {
  try {
    await clock.setDayEnd(at);
  } catch (err) {
    reportError(err, "Couldn't change when the day ends");
  }
}
</script>

<svelte:head><title>Settings · localagent</title></svelte:head>

{#snippet row(label: string, hint: string | undefined, control: import("svelte").Snippet)}
  <div class="mx-gutter flex min-h-row items-center gap-4 py-2">
    <div class="min-w-0 flex-1">
      <p class="text-base text-fg">{label}</p>
      {#if hint}<p class="text-sm text-fg-subtle">{hint}</p>{/if}
    </div>
    {@render control()}
  </div>
{/snippet}

{#snippet themeControl()}
  <SegmentedControl
    label="Theme"
    bind:value={userPrefersMode.current}
    options={[
      { value: "system", label: "System" },
      { value: "light", label: "Light" },
      { value: "dark", label: "Dark" },
    ]}
  />
{/snippet}
{#snippet pushControl()}
  {#if !push.supported}
    <span class="text-sm text-fg-subtle">Not supported here</span>
  {:else if push.permission === "granted"}
    <span class="text-sm text-fg-muted">On</span>
  {:else}
    <Button onclick={() => push.enable()}>Turn on</Button>
  {/if}
{/snippet}
{#snippet keysControl()}
  <Button onclick={() => (shortcuts.helpOpen = true)}>Show shortcuts</Button>
{/snippet}
{#snippet calendarsControl()}
  <Button href="/settings/calendars">Manage</Button>
{/snippet}
{#snippet habitsControl()}
  <Button href="/habits/settings">Manage</Button>
{/snippet}
{#snippet dayEndControl()}
  <Select aria-label="Day ends at" size="sm" class="w-32 shrink-0" bind:value={() => dayEnd, (v) => void changeDayEnd(v)}>
    {#each dayEnds as at (at)}<option value={at}>{at === "00:00" ? "Midnight" : at}</option>{/each}
  </Select>
{/snippet}
{#snippet paletteHint()}<Kbd keys="mod+k" />{/snippet}

<Page title="Settings">
  <ListSection title="Appearance">
    {@render row("Theme", undefined, themeControl)}
  </ListSection>

  <ListSection title="Day">
    {@render row(
      "Day ends at",
      "Until then, late nights still count for the day before.",
      dayEndControl,
    )}
    {@render row("Habits", "Daily targets, evening nudges and days off.", habitsControl)}
  </ListSection>

  <ListSection title="Calendar">
    {@render row("Calendars", "Your calendars, iCloud and subscriptions.", calendarsControl)}
    <div class="mx-gutter flex flex-col gap-2 py-2 sm:flex-row sm:items-center sm:justify-between">
      <span>Week starts on</span>
      <SegmentedControl
        label="Week starts on"
        bind:value={weekStart.value}
        options={[
          { value: "monday", label: "Monday" },
          { value: "sunday", label: "Sunday" },
          { value: "system", label: "System" },
        ]}
      />
    </div>
  </ListSection>

  <ListSection title="Notifications">
    {@render row(
      "Agent messages and reminders",
      push.supported && push.permission !== "granted" ? "Get notified when the app is closed." : undefined,
      pushControl,
    )}
  </ListSection>

  <ListSection title="Keyboard" class="max-md:hidden">
    {@render row("Shortcuts", "Press ? anywhere to see them.", keysControl)}
    {@render row("Search and commands", undefined, paletteHint)}
  </ListSection>
</Page>
