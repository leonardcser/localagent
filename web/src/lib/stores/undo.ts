import Trash from "@lucide/svelte/icons/trash-2";
import { toasts } from "#lib/ui/toast.svelte.ts";

type Commit = (keepalive: boolean) => Promise<unknown>;

const UNDO_MS = 5000;
const pending = new Set<(keepalive: boolean) => void>();
let listening = false;

/** Runs every pending commit now: the page may not come back. */
function flush() {
  for (const run of [...pending]) run(true);
}

function listen() {
  if (listening) return;
  listening = true;
  addEventListener("pagehide", flush);
  // Phones often drop a background app without a pagehide.
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "hidden") flush();
  });
}

/**
 * A destructive change with an Undo toast. The caller has already applied it
 * locally; `commit` makes it permanent once the toast has had its chance,
 * `revert` restores the local state on Undo or when the commit fails. Leaving
 * the page commits at once, with `keepalive` so the request outlives it.
 */
export function undoable(
  message: string,
  commit: Commit,
  revert: () => void,
  detail?: string,
) {
  listen();
  /** Ends the wait; false when it is over already. */
  const settle = () => {
    clearTimeout(timer);
    return pending.delete(run);
  };
  const run = (keepalive: boolean) => {
    if (!settle()) return;
    toasts.dismiss(toast);
    void commit(keepalive).catch(revert);
  };
  const timer = setTimeout(() => run(false), UNDO_MS);
  pending.add(run);
  const toast = toasts.show(message, {
    detail,
    icon: Trash,
    action: {
      label: "Undo",
      run: () => {
        if (settle()) revert();
      },
    },
  });
}
