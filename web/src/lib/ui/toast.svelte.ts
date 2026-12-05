export type ToastKind = "info" | "error";

export interface Toast {
  id: number;
  kind: ToastKind;
  message: string;
  action?: { label: string; run: () => void };
}

let nextId = 0;

/** App-wide toast queue. Render <Toaster /> once in the shell. */
class Toasts {
  items = $state<Toast[]>([]);

  show(message: string, opts: Partial<Omit<Toast, "id" | "message">> = {}) {
    const id = ++nextId;
    this.items = [
      ...this.items.slice(-2),
      { id, kind: "info", message, ...opts },
    ];
    setTimeout(() => this.dismiss(id), opts.kind === "error" ? 8000 : 4000);
    return id;
  }

  error(message: string, retry?: () => void) {
    return this.show(message, {
      kind: "error",
      action: retry ? { label: "Retry", run: retry } : undefined,
    });
  }

  dismiss(id: number) {
    this.items = this.items.filter((t) => t.id !== id);
  }
}

export const toasts = new Toasts();
