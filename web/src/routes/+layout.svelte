<script lang="ts">
import "../app.css";
import { Tooltip } from "bits-ui";
import { ModeWatcher } from "mode-watcher";
import { onMount } from "svelte";
import { localDay } from "#lib/domain/dates.ts";
import CommandPalette from "#lib/features/shell/CommandPalette.svelte";
import SessionNotice from "#lib/features/shell/SessionNotice.svelte";
import ShortcutsDialog from "#lib/features/shell/ShortcutsDialog.svelte";
import Sidebar from "#lib/features/shell/Sidebar.svelte";
import TabBar from "#lib/features/shell/TabBar.svelte";
import { installShortcuts } from "#lib/features/shell/shortcuts.svelte.ts";
import VoiceOverlay from "#lib/features/voice/VoiceOverlay.svelte";
import { voice } from "#lib/features/voice/voice.svelte.ts";
import { registerServiceWorker } from "#lib/serviceWorker.ts";
import { chat } from "#lib/stores/chat.svelte.ts";
import { live } from "#lib/stores/live.svelte.ts";
import { session } from "#lib/stores/session.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Toaster from "#lib/ui/Toaster.svelte";

let { children } = $props();

let ready = $derived(session.status === "ok");

$effect(() => {
  if (session.status !== "checking")
    document.getElementById("app-loader")?.remove();
});

// Data and the live connection start once the session is known to be valid,
// and stay up across page changes.
$effect(() => {
  if (!ready) return;
  void tasks.load();
  void chat.load();
  return live.start();
});

// Show "Reconnecting" only for drops that last, not for instant retries.
let offline = $state(false);
$effect(() => {
  if (live.online) {
    offline = false;
    return;
  }
  const t = setTimeout(() => (offline = true), 4000);
  return () => clearTimeout(t);
});

onMount(() => {
  const stopSession = session.start();
  const stopShortcuts = installShortcuts();
  registerServiceWorker();
  // Keep "today" right across midnight and after the phone wakes up.
  const tick = () => {
    const day = localDay();
    if (tasks.today !== day) tasks.today = day;
  };
  const timer = setInterval(tick, 60_000);
  document.addEventListener("visibilitychange", tick);
  return () => {
    stopSession();
    stopShortcuts();
    clearInterval(timer);
    document.removeEventListener("visibilitychange", tick);
  };
});
</script>

<ModeWatcher darkClassNames={["dark"]} lightClassNames={["light"]} />
<Tooltip.Provider delayDuration={600} skipDelayDuration={300}>
  {#if session.status === "signed-out" || session.status === "unreachable"}
    <SessionNotice />
  {:else if ready}
    <div class="fixed inset-0 flex pl-safe pr-safe">
      <div class="max-md:hidden">
        <Sidebar />
      </div>
      <div class="flex min-w-0 flex-1 flex-col">
        <main class="relative min-h-0 flex-1 max-md:pt-safe">
          {@render children()}
        </main>
        <div class="md:hidden">
          <TabBar />
        </div>
      </div>
    </div>

    {#if offline}
      <div
        role="status"
        class="fixed top-[calc(env(safe-area-inset-top)+8px)] left-1/2 z-40 -translate-x-1/2 rounded-full bg-raised px-3 py-1 text-sm text-fg-muted shadow-float animate-[fade-in_200ms]"
      >
        Reconnecting…
      </div>
    {/if}

    <CommandPalette />
    <ShortcutsDialog />
    <Toaster class="bottom-[calc(env(safe-area-inset-bottom)+4.5rem)] md:bottom-6" />
    {#if voice.active}<VoiceOverlay />{/if}
  {/if}
</Tooltip.Provider>
