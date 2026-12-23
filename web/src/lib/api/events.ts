import type {
  Account,
  ActivityEvent,
  Calendar,
  ChatMessage,
  Entry,
  Goal,
  Link,
  Note,
  Project,
  Session,
  Tag,
  Task,
} from "./types.ts";

type Change = "created" | "updated" | "deleted";

export type CodingCard = { id: string; content: string; permission: boolean };

/** Everything the gateway pushes over /api/events. */
export type LiveEvent =
  | { type: "status"; processing: boolean; client_id?: string }
  | { type: "confirmations"; pending: CodingCard[] }
  | ({ type: "message" } & ChatMessage)
  | { type: "dismissed"; id: number }
  | { type: "retracted"; id: number }
  | { type: "activity"; event: ActivityEvent }
  | { type: "task"; action: Change; task: Task }
  | { type: "tag"; action: Change; tag: Tag }
  | { type: "link"; action: Change; link: Link }
  | { type: "entry"; action: Change; entry: Entry }
  | { type: "goal"; action: Change; goal: Goal }
  | { type: "project"; action: Change; project: Project }
  | { type: "note"; action: Change; note: Note }
  | { type: "session"; action: Change; session: Session }
  | { type: "focusTarget"; focusTarget: number }
  | { type: "dayEnd"; dayEnd: string }
  | { type: "calendar"; action: Change; calendar: Calendar }
  | { type: "account"; action: Change; account: Account }
  /** Entries changed in bulk (a sync, an import, a deleted tag or calendar). */
  | { type: "entries" }
  /** Calendars changed in bulk (an account removed). */
  | { type: "calendars" }
  /** Habits, their days or days off changed. */
  | { type: "habits" };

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
