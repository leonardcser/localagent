import { getHistory, sendMessage, uploadFile } from "#lib/api/chat.ts";
import { reportError } from "#lib/api/client.ts";
import type { ActivityEvent, HistoryItem } from "#lib/api/types.ts";
import { buildTimeline, isNoise, type RawItem } from "#lib/domain/timeline.ts";

const DISMISSED_KEY = "agent-dismissed";

function loadDismissed(): Set<string> {
  try {
    return new Set(JSON.parse(localStorage.getItem(DISMISSED_KEY) ?? "[]"));
  } catch {
    return new Set();
  }
}

function toRaw(item: HistoryItem): RawItem {
  return item.type === "message"
    ? { ...item, content: item.content ?? "", media: item.media ?? [] }
    : { ...item, type: "activity" };
}

/** The agent conversation: history, live messages, the outgoing draft. */
class Chat {
  items = $state<RawItem[]>([]);
  loaded = $state(false);
  processing = $state(false);
  draft = $state("");
  attachments = $state<string[]>([]);
  uploading = $state(0);
  /** Agent messages that arrived while the Agent page was not shown. */
  unread = $state(0);
  /** Set by the Agent page while it is mounted. */
  viewing = false;
  dismissed = $state(loadDismissed());
  /** Bumped to ask the composer to take focus (palette, "c" shortcut). */
  focusRequest = $state(0);

  entries = $derived(buildTimeline(this.items));

  private loading: Promise<void> | null = null;

  /** Loads history once; later calls reuse the cached timeline. */
  load(): Promise<void> {
    this.loading ??= this.fetch();
    return this.loading;
  }

  resync() {
    if (this.loaded) void this.fetch();
  }

  private async fetch() {
    try {
      const history = await getHistory();
      this.items = history.items.map(toRaw);
      this.loaded = true;
    } catch (err) {
      this.loading = null;
      reportError(err, "Couldn't load the conversation", () => this.load());
    }
  }

  receive(content: string) {
    this.processing = false;
    this.items.push({
      type: "message",
      role: "assistant",
      content,
      timestamp: new Date().toISOString(),
    });
    if (!this.viewing && !isNoise(content)) this.unread++;
  }

  receiveActivity(event: ActivityEvent) {
    const queued = this.items.find((i) => i.type === "message" && i.queued);
    if (queued && queued.type === "message") queued.queued = false;
    this.items.push({ type: "activity", ...event });
  }

  async send() {
    const content = this.draft.trim();
    const media = [...this.attachments];
    if ((!content && media.length === 0) || this.uploading > 0) return;
    const message: RawItem = {
      type: "message",
      role: "user",
      content,
      media,
      timestamp: new Date().toISOString(),
      queued: this.processing,
    };
    this.items.push(message);
    this.draft = "";
    this.attachments = [];
    this.processing = true;
    try {
      await sendMessage(content, media);
    } catch (err) {
      this.processing = false;
      this.items = this.items.filter((i) => i !== message);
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

  dismiss(key: string) {
    this.dismissed = new Set([...this.dismissed, key]);
    try {
      localStorage.setItem(
        DISMISSED_KEY,
        JSON.stringify([...this.dismissed].slice(-500)),
      );
    } catch {
      // Private mode: dismissal lasts for this session only.
    }
  }
}

export const chat = new Chat();
