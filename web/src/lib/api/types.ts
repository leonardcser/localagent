// Wire types of the gateway JSON API (pkg/webchat).

export interface Task {
  id: string;
  title: string;
  description?: string;
  status: "todo" | "doing" | "done";
  flagged: boolean;
  /** A link the task is about; "read later" tasks carry one. */
  url?: string;
  due?: string;
  recurrence?: string;
  tags?: string[];
  reminders?: string[];
  parentId?: string;
  order: number;
  createdAtMs: number;
  updatedAtMs: number;
  doneAtMs?: number;
}

/** Fields to change; `null` clears a field on the server. */
export type TaskPatch = {
  [K in keyof Task]?: Task[K] | null;
};

export interface ActivityEvent {
  event_type: string;
  timestamp: string;
  message: string;
  detail?: Record<string, unknown>;
}

/** Where a chat message came from. Everything but user and reply is proactive. */
export type MessageSource =
  | "user"
  | "reply"
  | "reminder"
  | "heartbeat"
  | "cron"
  | "system";

/** A message of the chat timeline, as history and live events carry it. */
export interface ChatMessage {
  /** Stable and increasing with time; the paging cursor. */
  id: number;
  ts: string;
  role: "user" | "assistant";
  source: MessageSource;
  content?: string;
  /** Upload names, see mediaUrl. */
  media?: string[];
  dismissed: boolean;
  /** The tool trace of the turn that produced a reply. */
  activity?: ActivityEvent[];
}

/** One page of history, oldest first; `has_more` when older pages exist. */
export interface HistoryPage {
  messages: ChatMessage[];
  has_more: boolean;
}
