import type { ActivityEvent, Block, Task } from "./types.ts";

/** Everything the gateway pushes over /api/events. */
export type LiveEvent =
  | { type: "status"; processing: boolean; client_id?: string }
  | { type: "message"; role: "assistant"; content: string }
  | { type: "activity"; event: ActivityEvent }
  | { type: "task"; action: "created" | "updated" | "deleted"; task: Task }
  | {
      type: "block";
      action: "created" | "updated" | "deleted";
      block: Block;
    };

export interface EventHandlers {
  onEvent: (event: LiveEvent) => void;
  /** Connection (re)established; `resumed` is true after a drop. */
  onOpen: (resumed: boolean) => void;
  onDown: () => void;
}

/**
 * One EventSource for the whole app. The browser retries transient drops by
 * itself; when it gives up (CLOSED, e.g. a sign-in redirect) we reconnect
 * with backoff. Returns a function that closes the stream for good.
 */
export function connectEvents(handlers: EventHandlers): () => void {
  let source: EventSource | null = null;
  let opened = false;
  let retry = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let closed = false;

  function open() {
    source = new EventSource("/api/events");
    source.onopen = () => {
      handlers.onOpen(opened);
      opened = true;
      retry = 0;
    };
    source.onmessage = (e) => {
      let data: LiveEvent;
      try {
        data = JSON.parse(e.data);
      } catch {
        return;
      }
      handlers.onEvent(data);
    };
    source.onerror = () => {
      handlers.onDown();
      if (source?.readyState === EventSource.CLOSED && !closed) {
        source = null;
        timer = setTimeout(open, Math.min(30_000, 1000 * 2 ** retry++));
      }
    };
  }

  open();
  return () => {
    closed = true;
    clearTimeout(timer);
    source?.close();
  };
}
