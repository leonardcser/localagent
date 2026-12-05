import { request } from "./client.ts";
import type { History } from "./types.ts";

export function getHistory(signal?: AbortSignal): Promise<History> {
  return request<History>("GET", "/api/history", undefined, { signal });
}

export function sendMessage(content: string, media: string[]): Promise<void> {
  return request("POST", "/api/messages", { content, media });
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

/** Tells the gateway whether this tab is visible, so it can skip push. */
export function reportActive(clientId: string, active: boolean): Promise<void> {
  return request("POST", "/api/active", { client_id: clientId, active });
}

export function mediaUrl(name: string): string {
  return `/api/media/${encodeURIComponent(name.split("/").pop() ?? name)}`;
}

/** Streams speech for `text` as a WAV response body. */
export async function speech(
  text: string,
  signal: AbortSignal,
): Promise<ReadableStream<Uint8Array>> {
  const res = await fetch("/api/tts", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ text }),
    signal,
  });
  if (!res.ok || !res.body) throw new Error(`Speech failed (${res.status})`);
  return res.body;
}
