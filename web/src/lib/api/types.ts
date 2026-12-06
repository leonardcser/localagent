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

export type HistoryItem =
  | {
      type: "message";
      role: "user" | "assistant";
      content: string;
      media?: string[];
      timestamp: string;
    }
  | ({ type: "activity" } & ActivityEvent);

export interface History {
  summary?: string;
  items: HistoryItem[];
}
