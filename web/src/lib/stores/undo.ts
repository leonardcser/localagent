import Trash from "@lucide/svelte/icons/trash-2";
import { toasts } from "#lib/ui/toast.svelte.ts";

const pending = new Set<() => void>();
let listening = false;

/** Runs every pending commit now (the page is going away). */
function flush() {
  for (const commit of [...pending]) commit();
}

/**
 * A destructive change with an Undo toast. The caller has already applied it
 * locally; `commit` makes it permanent once the toast has had its chance,
 * `revert` restores the local state on Undo. Closing the tab commits at once.
 */
export function undoable(
  message: string,
  commit: () => Promise<unknown>,
  revert: () => void,
) {
  if (!listening) {
    addEventListener("pagehide", flush);
    listening = true;
  }
  let done = false;
  const run = () => {
    if (done) return;
    done = true;
    clearTimeout(timer);
    pending.delete(run);
    void commit().catch(revert);
  };
  const timer = setTimeout(run, 5000);
  pending.add(run);
  toasts.show(message, {
    icon: Trash,
    action: {
      label: "Undo",
      run: () => {
        if (done) return;
        done = true;
        clearTimeout(timer);
        pending.delete(run);
        revert();
      },
    },
  });
}
