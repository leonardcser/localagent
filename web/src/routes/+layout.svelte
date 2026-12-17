<script lang="ts">
import "../app.css";
import { Tooltip } from "bits-ui";
import { ModeWatcher } from "mode-watcher";
import { onMount, tick, untrack } from "svelte";
import { beforeNavigate, goto, preloadCode } from "$app/navigation";
import { page } from "$app/state";
import {
  applyNewVersion,
  loadNewVersion,
  updateReady,
  watchForUpdates,
} from "#lib/features/shell/appUpdate.ts";
import CommandPalette from "#lib/features/shell/CommandPalette.svelte";
import SessionNotice from "#lib/features/shell/SessionNotice.svelte";
import ShortcutsDialog from "#lib/features/shell/ShortcutsDialog.svelte";
import Sidebar from "#lib/features/shell/Sidebar.svelte";
import TabBar from "#lib/features/shell/TabBar.svelte";
import DetailHost from "#lib/features/shell/DetailHost.svelte";
import { installShortcuts } from "#lib/features/shell/shortcuts.svelte.ts";
import {
  keyboard,
  trackKeyboard,
} from "#lib/features/shell/keyboard.svelte.ts";
import { focusMode } from "#lib/features/shell/focusMode.svelte.ts";
import VoiceOverlay from "#lib/features/voice/VoiceOverlay.svelte";
import { voice } from "#lib/features/voice/voice.svelte.ts";
import { readsSettled } from "#lib/api/client.ts";
import { registerServiceWorker } from "#lib/serviceWorker.ts";
import {
  agentItem,
  planItems,
  tabItems,
  todayItem,
} from "#lib/features/shell/nav.ts";
import SessionEditor from "#lib/features/sessions/SessionEditor.svelte";
import GoalEditor from "#lib/features/goals/GoalEditor.svelte";
import { goalUi } from "#lib/features/goals/goalUi.svelte.ts";
import AddLink from "#lib/features/projects/AddLink.svelte";
import ProjectEditor from "#lib/features/projects/ProjectEditor.svelte";
import { projectUi } from "#lib/features/projects/projectUi.svelte.ts";
import SessionPill from "#lib/features/sessions/SessionPill.svelte";
import { live } from "#lib/stores/live.svelte.ts";
import { session } from "#lib/stores/session.svelte.ts";
import { sessions } from "#lib/stores/sessions.svelte.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import BackButton from "#lib/features/shell/BackButton.svelte";
import { setPageBack } from "#lib/ui/pageBack.ts";
import Toaster from "#lib/ui/Toaster.svelte";

let { children } = $props();

setPageBack(BackButton);

let ready = $derived(session.status === "ok");

/** Fades out the loader from app.html. */
function reveal() {
  const loader = document.getElementById("app-loader");
  if (!loader) return;
  loader.classList.add("done");
  setTimeout(() => loader.remove(), 200);
}

$effect(() => {
  if (session.status === "signed-out" || session.status === "unreachable")
    reveal();
});

// Data and the live connection start once the session is known to be valid,
// and stay up across page changes. The loader covers the shell until the
// first data has arrived, so a reload paints once instead of shifting as each
// part loads; a slow connection shows the page's skeletons after a moment.
$effect(() => {
  if (!ready) return;
  // Store reads during startup must not restart the live connection.
  return untrack(() => {
    const stop = live.start(async () => !(await applyNewVersion()));
    void tick()
      .then(() =>
        Promise.race([
          readsSettled(),
          new Promise((done) => setTimeout(done, 3000)),
        ]),
      )
      .then(() => tick())
      .then(reveal);
    return stop;
  });
});

$effect(() => {
  // Navigation mounts after Kit's initial scan. Prioritize the shell data first.
  if (!ready || !tasks.loaded) return;
  const connection = (
    navigator as Navigator & { connection?: { saveData: boolean } }
  ).connection;
  if (connection?.saveData) return;
  const items = matchMedia("(min-width: 56.25rem)").matches
    ? [todayItem, agentItem, ...planItems]
    : tabItems;
  for (const { href } of items) void preloadCode(href).catch(() => {});
});

// Deep links (push notifications, the palette from another tab) open a task
// with ?select=<id>; it becomes in-page state so a reload lands on the list.
$effect(() => {
  const id = page.url.searchParams.get("select");
  if (!id) return;
  const url = new URL(page.url.href);
  url.searchParams.delete("select");
  void goto(url, { shallow: true, replace: true, state: { taskId: id } });
});

// After a deploy, the next navigation loads the new build.
beforeNavigate(({ willUnload, to }) => {
  if (updateReady() && !willUnload && to?.url) loadNewVersion(to.url.href);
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
  // The app started: the loader now only waits for data.
  const loader = document.getElementById("app-loader");
  if (loader) loader.dataset.started = "true";
  const stopSession = session.start();
  const stopShortcuts = installShortcuts();
  const stopKeyboard = trackKeyboard();
  const stopUpdates = watchForUpdates();
  registerServiceWorker();
  // Keep the clock right across midnight and after the phone wakes up.
  const tick = () => clock.tick();
  const timer = setInterval(tick, 60_000);
  document.addEventListener("visibilitychange", tick);
  // Deletes wait for their Undo; send them before the page goes away.
  const flush = (e: Event) => {
    if (e.type === "pagehide" || document.visibilityState === "hidden")
      tasks.flushDeletes();
  };
  document.addEventListener("visibilitychange", flush);
  window.addEventListener("pagehide", flush);
  return () => {
    stopSession();
    stopShortcuts();
    stopKeyboard();
    stopUpdates();
    clearInterval(timer);
    document.removeEventListener("visibilitychange", tick);
    document.removeEventListener("visibilitychange", flush);
    window.removeEventListener("pagehide", flush);
  };
});
</script>

<ModeWatcher darkClassNames={["dark"]} lightClassNames={["light"]} />
<Tooltip.Provider delayDuration={600} skipDelayDuration={300}>
  {#if session.status === "signed-out" || session.status === "unreachable"}
    <SessionNotice />
  {:else if ready}
    <div
      class="fixed inset-0 flex pl-safe pr-safe"
      style:bottom={keyboard.visible === null ? undefined : "auto"}
      style:height={keyboard.visible === null ? undefined : `${keyboard.visible}px`}
    >
      {#if !focusMode.on}
        <div class="max-md:hidden">
          <Sidebar />
        </div>
      {/if}
      <div class="flex min-w-0 flex-1 flex-col">
        <main class="relative min-h-0 flex-1 max-md:pt-safe">
          {@render children()}
        </main>
        {#if !focusMode.on && keyboard.visible === null}
          <div class="md:hidden">
            <SessionPill class="mx-3 mb-2 shadow-float" />
            <TabBar />
          </div>
        {/if}
      </div>
      <DetailHost />
    </div>
    <!-- iOS draws a blurred scroll edge under the status bar of the home
         screen app, spilling into the page header, unless a fixed bar with a
         solid color sits at the top edge. -->
    <div aria-hidden="true" class="pointer-events-none fixed inset-x-0 top-0 z-30 h-[env(safe-area-inset-top)] bg-bg md:hidden"></div>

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
    <SessionEditor />
    {#if goalUi.draft}
      {#key goalUi.draft}
        <GoalEditor bind:open={() => true, (v) => { if (!v) goalUi.close(); }} goal={goalUi.draft.goal} defaults={goalUi.draft.defaults} />
      {/key}
    {/if}
    {#if projectUi.draft}
      {#key projectUi.draft}
        <ProjectEditor bind:open={() => true, (v) => { if (!v) projectUi.close(); }} project={projectUi.draft.project} />
      {/key}
    {/if}
    {#if projectUi.linking}
      <AddLink bind:open={() => true, (v) => { if (!v) projectUi.linking = null; }} project={projectUi.linking} />
    {/if}
    <!-- Level with the add button: above the tab bar, and the session pill. -->
    <Toaster class={["md:bottom-6", sessions.current ? "bottom-[calc(var(--tabbar-height)+var(--spacing-ctl-md)+1.875rem)]" : "bottom-[calc(var(--tabbar-height)+1.375rem)]"]} />
    {#if voice.active}<VoiceOverlay />{/if}
  {/if}
</Tooltip.Provider>
