import { updated } from "$app/state";
import { voice } from "#lib/features/voice/voice.svelte.ts";
import { toasts } from "#lib/ui/toast.svelte.ts";

// A deploy leaves open pages running the old build against the new gateway.
// Once SvelteKit sees a newer version, the page reloads when nobody would
// notice: in the background, or right as the app comes back. Otherwise it
// offers a reload and the next navigation loads the new build (see the layout).

/** How long after coming back a reload still goes unnoticed. */
const RESUME_MS = 5000;

let resumedAt = 0;
let offered = false;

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

/** Checks for a new version and applies it; true when the page reloads. */
export async function applyNewVersion(): Promise<boolean> {
  if (!(await updated.check())) return false;
  const unnoticed =
    document.visibilityState === "hidden" || Date.now() - resumedAt < RESUME_MS;
  if (unnoticed && !busy()) {
    location.reload();
    return true;
  }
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
