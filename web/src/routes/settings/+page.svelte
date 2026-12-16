<script lang="ts">
import { userPrefersMode } from "mode-watcher";
import { shortcuts } from "#lib/features/shell/shortcuts.svelte.ts";
import { push } from "#lib/stores/push.svelte.ts";
import { weekStart } from "#lib/stores/weekStart.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Kbd from "#lib/ui/Kbd.svelte";
import ListSection from "#lib/ui/ListSection.svelte";
import Page from "#lib/ui/Page.svelte";
import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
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
{#snippet paletteHint()}<Kbd keys="mod+k" />{/snippet}

<Page title="Settings">
  <ListSection title="Appearance">
    {@render row("Theme", undefined, themeControl)}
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
