// Wire types of the gateway JSON API (pkg/webchat).

export interface Task {
  id: string;
  title: string;
  description?: string;
  status: "todo" | "doing" | "done";
  /** How far along a task in progress is, from 0 to 100. */
  progress?: number;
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

/** A time block: a span of the calendar reserved for a task. */
export interface Block {
  id: string;
  taskId: string;
  startAtMs: number;
  endAtMs: number;
  note?: string;
  createdAtMs: number;
}

export type BlockPatch = Partial<
  Pick<Block, "taskId" | "startAtMs" | "endAtMs">
> & {
  note?: string | null;
};

/** The color chosen for an area (a top-level tag). */
export interface Area {
  name: string;
  hue: number;
}

/** A saved link of the link library. */
export interface Link {
  id: string;
  url: string;
  title?: string;
  description?: string;
  tags?: string[];
  createdAtMs: number;
  updatedAtMs: number;
}

export type LinkPatch = {
  [K in "url" | "title" | "description" | "tags"]?: Link[K] | null;
};

export type ImageJobType = "generate" | "edit" | "upscale";

/** An image job of the Images page; results are fetched by index. */
export interface ImageJob {
  id: string;
  type: ImageJobType;
  model: string;
  prompt: string;
  negative_prompt?: string;
  width: number;
  height: number;
  seed?: number;
  steps?: number;
  guidance_scale?: number;
  scale?: number;
  count: number;
  source_images?: number;
  status: "pending" | "generating" | "done" | "error";
  image_count: number;
  error?: string;
  created_at: string;
}

export interface ImageModels {
  generate: string[];
  edit: string[];
  upscale: string[];
  loaded_model: string | null;
}

export interface ActivityEvent {
  event_type: string;
  timestamp: string;
  message: string;
  detail?: Record<string, unknown>;
}

/**
 * Where a chat message came from: typed by the user, said in a voice call,
 * the agent's reply, or proactive (reminder, heartbeat, cron, system).
 */
export type MessageSource =
  | "user"
  | "voice"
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
