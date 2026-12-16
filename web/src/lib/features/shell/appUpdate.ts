import { voice } from "#lib/features/voice/voice.svelte.ts";
import { toasts } from "#lib/ui/toast.svelte.ts";

// A deploy leaves open pages running the old build against the new gateway.
// Once the server has a newer version, the page reloads when nobody would
// notice: in the background, or right as the app comes back. Otherwise it
// offers a reload and the next navigation loads the new build (see the layout).

/** How long after coming back a reload still goes unnoticed. */
const RESUME_MS = 5000;
const RELOADED_KEY = "localagent-update-reload";

let resumedAt = 0;
let offered = false;
let stale = false;

/** Whether the server has a newer build than this page. */
export function updateReady(): boolean {
  return stale;
}

async function checkVersion(): Promise<boolean> {
  if (import.meta.env.DEV || stale) return stale;
  try {
    const res = await fetch("/_app/version.json", { cache: "no-cache" });
    if (res.ok) stale = (await res.json()).version !== __APP_VERSION__;
  } catch {
    // Offline or signed out: no news.
  }
  return stale;
}

/** Whether a reload now would lose what the user is doing. */
function busy(): boolean {
  if (voice.active) return true;
  const el = document.activeElement;
  return (
    el instanceof HTMLTextAreaElement ||
    (el instanceof HTMLInputElement && el.value !== "") ||
    (el instanceof HTMLElement && el.isContentEditable)
  );
}

/**
 * Loads the new build, by reloading or at `url`. At most once a minute: a page
 * that still boots the old build must not reload in a loop. False when skipped.
 */
export function loadNewVersion(url?: string): boolean {
  try {
    const last = Number(sessionStorage.getItem(RELOADED_KEY)) || 0;
    if (Date.now() - last < 60_000) return false;
    sessionStorage.setItem(RELOADED_KEY, String(Date.now()));
  } catch {
    return false;
  }
  if (url) location.href = url;
  else location.reload();
  return true;
}

/** Checks for a new version and applies it; true when the page reloads. */
export async function applyNewVersion(): Promise<boolean> {
  if (!(await checkVersion())) return false;
  const unnoticed =
    document.visibilityState === "hidden" || Date.now() - resumedAt < RESUME_MS;
  if (unnoticed && !busy() && loadNewVersion()) return true;
  if (!offered) {
    offered = true;
    toasts.show("A new version is ready", {
      action: { label: "Reload", run: () => location.reload() },
    });
  }
  return false;
}

/** Checks whenever the app goes to the background or comes back. */
export function watchForUpdates(): () => void {
  const onVisibility = () => {
    if (document.visibilityState === "visible") resumedAt = Date.now();
    void applyNewVersion();
  };
  document.addEventListener("visibilitychange", onVisibility);
  return () => document.removeEventListener("visibilitychange", onVisibility);
}
