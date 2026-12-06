// Wire types of the gateway JSON API (pkg/webchat).

export interface Task {
  id: string;
  title: string;
  description?: string;
  status: "todo" | "done";
  priority?: string;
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

/** A span of time set aside for a task. */
export interface Block {
  id: string;
  taskId: string;
  startAtMs: number;
  endAtMs: number;
  note?: string;
  createdAtMs: number;
}

export type BlockPatch = Partial<
  Pick<Block, "taskId" | "startAtMs" | "endAtMs" | "note">
>;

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
