import {
  dismissMessage,
  getHistory,
  sendMessage,
  stopTurn,
  uploadFile,
} from "#lib/api/chat.ts";
import { reportError } from "#lib/api/client.ts";
import type { ActivityEvent, ChatMessage } from "#lib/api/types.ts";
import { type Shown, shownBy } from "#lib/domain/shown.ts";
import {
  buildTimeline,
  fromMessage,
  type RawItem,
} from "#lib/domain/timeline.ts";

/** Messages fetched per history page. */
const PAGE = 50;

/** The agent conversation: history, live messages, the outgoing draft. */
class Chat {
  items = $state<RawItem[]>([]);
  loaded = $state(false);
  /** Older messages exist on the server. */
  hasMore = $state(false);
  loadingEarlier = $state(false);
  processing = $state(false);
  draft = $state("");
  attachments = $state<string[]>([]);
  uploading = $state(0);
  /** Agent messages that arrived while the Agent page was not shown. */
  unread = $state(0);
  /** Set by the Agent page while it is mounted. */
  viewing = false;
  /** What the agent showed live since the app opened, oldest first. */
  shown = $state<Shown[]>([]);
  /** Bumped to ask the composer to take focus (palette, "c" shortcut). */
  focusRequest = $state(0);
  /** This device stopped the turn: a message taken back returns to the draft. */
  private stopping = false;

  entries = $derived(buildTimeline(this.items));

  private loading: Promise<void> | null = null;

  /** Loads the newest page once; later calls reuse the cached timeline. */
  load(): Promise<void> {
    this.loading ??= this.refresh();
    return this.loading;
  }

  async refresh() {
    try {
      const page = await getHistory({ limit: PAGE });
      // Keep older pages already loaded when they connect to the new one.
      const first = page.messages[0]?.id;
      const older =
        first && this.oldestId !== undefined && this.oldestId < first
          ? this.items.filter(
              (i) => i.type === "message" && i.id !== undefined && i.id < first,
            )
          : [];
      this.items = [...older, ...page.messages.flatMap(fromMessage)];
      if (older.length === 0) this.hasMore = page.has_more;
      this.loaded = true;
    } catch (err) {
      this.loading = null;
      reportError(err, "Couldn't load the conversation", () => this.load());
    }
  }

  private get oldestId(): number | undefined {
    for (const i of this.items) if (i.type === "message" && i.id) return i.id;
    return undefined;
  }

  /** Fetches the page before the oldest loaded message. */
  async loadEarlier() {
    const before = this.oldestId;
    if (!this.hasMore || this.loadingEarlier || before === undefined) return;
    this.loadingEarlier = true;
    try {
      const page = await getHistory({ before, limit: PAGE });
      this.items = [...page.messages.flatMap(fromMessage), ...this.items];
      this.hasMore = page.has_more;
    } catch (err) {
      reportError(err, "Couldn't load earlier messages");
    } finally {
      this.loadingEarlier = false;
    }
  }

  /** A message posted to the conversation, from any device or a call. */
  receive(message: ChatMessage) {
    if (this.items.some((i) => i.type === "message" && i.id === message.id))
      return;
    if (message.source === "user") {
      // Our own message, in flight: adopt the stored id.
      const mine = this.items.find(
        (i) =>
          i.type === "message" &&
          i.id === undefined &&
          i.role === "user" &&
          i.content === (message.content ?? ""),
      );
      if (mine?.type === "message") {
        mine.id = message.id;
        mine.timestamp = message.ts;
        return;
      }
    }
    // The turn ended another way: nothing will be taken back.
    if (message.role === "assistant") this.stopping = false;
    this.items.push(...fromMessage({ ...message, activity: [] }));
    if (message.role === "assistant" && !this.viewing) this.unread++;
  }

  receiveActivity(event: ActivityEvent) {
    const queued = this.items.find((i) => i.type === "message" && i.queued);
    if (queued && queued.type === "message") queued.queued = false;
    this.items.push({ type: "activity", ...event });
    const view = shownBy(event);
    if (view) this.shown.push(view);
  }

  async send() {
    const content = this.draft.trim();
    const media = [...this.attachments];
    if ((!content && media.length === 0) || this.uploading > 0) return;
    const message: RawItem = {
      type: "message",
      role: "user",
      source: "user",
      content,
      media,
      timestamp: new Date().toISOString(),
      queued: this.processing,
    };
    this.items.push(message);
    // The array holds a reactive proxy of the message, not the object itself.
    const item = this.items[this.items.length - 1];
    this.draft = "";
    this.attachments = [];
    this.processing = true;
    try {
      const stored = await sendMessage(content, media);
      if (item.type === "message" && item.id === undefined) {
        item.id = stored.id;
        item.timestamp = stored.ts;
      }
    } catch (err) {
      this.processing = false;
      this.items = this.items.filter((i) => i !== item);
      this.draft = content;
      this.attachments = media;
      reportError(err, "Message not sent", () => this.send());
    }
  }

  async attach(files: Iterable<File>) {
    for (const file of files) {
      this.uploading++;
      try {
        this.attachments.push(await uploadFile(file));
      } catch (err) {
        reportError(err, `Couldn't attach ${file.name}`);
      } finally {
        this.uploading--;
      }
    }
  }

  detach(index: number) {
    this.attachments.splice(index, 1);
  }

  /** Stops the agent's turn. If it hadn't acted yet, the message comes back. */
  async stop() {
    this.stopping = true;
    try {
      if (!(await stopTurn()).stopped) this.stopping = false;
    } catch (err) {
      this.stopping = false;
      reportError(err, "Couldn't stop the agent");
    }
  }

  /** A message the agent never saw, removed on every device. */
  retract(id: number) {
    const item = this.items.find((i) => i.type === "message" && i.id === id);
    if (item?.type !== "message") return;
    this.items = this.items.filter((i) => i !== item);
    if (!this.stopping) return;
    this.stopping = false;
    if (this.draft.trim() || this.attachments.length) return;
    this.draft = item.content;
    this.attachments = [...item.media];
    this.focusRequest++;
  }

  /** Marks messages dismissed locally (also used for live "dismissed" events). */
  markDismissed(ids: number[]) {
    for (const i of this.items)
      if (i.type === "message" && i.id && ids.includes(i.id))
        i.dismissed = true;
  }

  /** Hides a card on every device; it comes back if the server refuses. */
  async dismiss(ids: number[]) {
    this.markDismissed(ids);
    try {
      await Promise.all(ids.map(dismissMessage));
    } catch (err) {
      for (const i of this.items)
        if (i.type === "message" && i.id && ids.includes(i.id))
          i.dismissed = false;
      reportError(err, "Couldn't dismiss the message");
    }
  }
}

export const chat = new Chat();
