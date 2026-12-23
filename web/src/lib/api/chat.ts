import { request } from "./client.ts";
import type { ChatMessage, HistoryPage } from "./types.ts";

/** The newest messages, or those before the message with id `before`. */
export function getHistory(
  opts: { before?: number; limit?: number; signal?: AbortSignal } = {},
): Promise<HistoryPage> {
  const query = new URLSearchParams();
  if (opts.before) query.set("before", String(opts.before));
  if (opts.limit) query.set("limit", String(opts.limit));
  const qs = query.size ? `?${query}` : "";
  return request<HistoryPage>("GET", `/api/history${qs}`, undefined, {
    signal: opts.signal,
  });
}

/** Sends a message and returns it as stored (with its id). */
export function sendMessage(
  content: string,
  media: string[],
): Promise<ChatMessage> {
  return request<ChatMessage>("POST", "/api/messages", { content, media });
}

export function decideCoding(id: string, allow: boolean): Promise<void> {
  return request("POST", `/api/coding/${id}/decision`, { allow });
}

/** Stops the agent's turn in progress. */
export function stopTurn(): Promise<{ stopped: boolean }> {
  return request("POST", "/api/stop");
}

/** Hides a proactive message (reminder, check-in) on every device. */
export function dismissMessage(id: number): Promise<void> {
  return request("POST", `/api/messages/${id}/dismiss`);
}

/** Uploads a file and returns its name, to pass in `sendMessage` media. */
export async function uploadFile(file: File): Promise<string> {
  const form = new FormData();
  form.append("file", file);
  const res = await request<{ name: string }>("POST", "/api/upload", form);
  return res.name;
}

export async function transcribe(file: File): Promise<string> {
  const form = new FormData();
  form.append("file", file);
  const res = await request<{ text?: string }>("POST", "/api/transcribe", form);
  return res.text?.trim() ?? "";
}

/**
 * Tells the gateway whether this tab is visible, so it can skip push. The
 * page often reports "hidden" while it is closing, so the request is
 * keepalive: an ordinary fetch would be cancelled with the page.
 */
export function reportActive(clientId: string, active: boolean): Promise<void> {
  return request(
    "POST",
    "/api/active",
    { client_id: clientId, active },
    { keepalive: true },
  );
}

/** An upload name, or a generated image's result URL, as a URL. */
export function mediaUrl(name: string): string {
  if (name.startsWith("/api/")) return name;
  return `/api/media/${encodeURIComponent(name.split("/").pop() ?? name)}`;
}

/** Streams speech for `text` as a WAV response body. */
export async function speech(
  text: string,
  signal: AbortSignal,
): Promise<ReadableStream<Uint8Array> | null> {
  const res = await fetch("/api/tts", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ text }),
    signal,
  });
  if (res.status === 204) return null;
  if (!res.ok || !res.body) throw new Error(`Speech failed (${res.status})`);
  return res.body;
}
