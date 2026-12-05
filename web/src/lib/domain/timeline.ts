// Turns the raw chat history (messages and activity events, oldest first)
// into what the Agent page shows: day separators, the user's messages, the
// agent's replies with their tool trace, and agent-initiated messages
// (reminders, heartbeat, cron) as compact cards. Noise is dropped and
// identical consecutive cards are collapsed.

import type { ActivityEvent } from "#lib/api/types.ts";
import { localDay } from "./dates.ts";

export type RawItem =
  | {
      type: "message";
      role: "user" | "assistant";
      content: string;
      media?: string[];
      timestamp: string;
      /** Sent from this tab, not yet picked up by the agent. */
      queued?: boolean;
    }
  | ({ type: "activity" } & ActivityEvent);

export type Entry =
  | { kind: "day"; key: string; day: string }
  | {
      kind: "user";
      key: string;
      content: string;
      media: string[];
      timestamp: string;
      queued: boolean;
    }
  | {
      kind: "reply";
      key: string;
      content: string;
      timestamp: string;
      trace: ActivityEvent[];
    }
  | {
      kind: "card";
      key: string;
      content: string;
      timestamp: string;
      /** How many identical messages in a row this card stands for. */
      count: number;
      trace: ActivityEvent[];
    }
  | { kind: "error"; key: string; content: string; timestamp: string }
  /** Activity of a turn still in progress (no message yet). */
  | { kind: "trace"; key: string; trace: ActivityEvent[] };

/** Agent messages that carry no information for the user. */
export function isNoise(content: string): boolean {
  const text = content.trim();
  if (!text) return true;
  if (/^[\s*_`"'.:-]*HEARTBEAT_OK[\s*_`"'.!]*$/i.test(text)) return true;
  if (/^(no response to give|no message sent)\b/i.test(text)) return true;
  return false;
}

export function isError(content: string): boolean {
  return /^Error processing message:/i.test(content.trim());
}

/** Agent messages within this window after a user message count as replies. */
const REPLY_WINDOW_MS = 10 * 60_000;

function time(ts: string): number {
  const t = Date.parse(ts);
  return Number.isNaN(t) ? 0 : t;
}

export function buildTimeline(items: RawItem[]): Entry[] {
  const out: Entry[] = [];
  let lastDay = "";
  let lastUserAt = Number.NEGATIVE_INFINITY;
  let trace: ActivityEvent[] = [];

  function dayFor(ts: string) {
    const t = time(ts);
    if (!t) return;
    const day = localDay(new Date(t));
    if (day !== lastDay) {
      out.push({ kind: "day", key: `day-${day}`, day });
      lastDay = day;
    }
  }

  items.forEach((item, i) => {
    const key = `${item.timestamp}-${i}`;
    if (item.type === "activity") {
      trace.push(item);
      return;
    }
    if (item.role === "user") {
      dayFor(item.timestamp);
      out.push({
        kind: "user",
        key,
        content: item.content,
        media: item.media ?? [],
        timestamp: item.timestamp,
        queued: item.queued ?? false,
      });
      lastUserAt = time(item.timestamp) || Date.now();
      trace = [];
      return;
    }
    const content = item.content;
    if (isNoise(content)) {
      trace = [];
      return;
    }
    dayFor(item.timestamp);
    if (isError(content)) {
      out.push({ kind: "error", key, content, timestamp: item.timestamp });
      trace = [];
      return;
    }
    const at = time(item.timestamp) || Date.now();
    if (at - lastUserAt <= REPLY_WINDOW_MS) {
      out.push({
        kind: "reply",
        key,
        content,
        timestamp: item.timestamp,
        trace,
      });
    } else {
      const prev = out[out.length - 1];
      if (prev?.kind === "card" && prev.content.trim() === content.trim()) {
        prev.count++;
        prev.timestamp = item.timestamp;
      } else {
        out.push({
          kind: "card",
          key,
          content,
          timestamp: item.timestamp,
          count: 1,
          trace,
        });
      }
    }
    trace = [];
  });

  if (trace.length > 0) {
    out.push({ kind: "trace", key: `trace-${trace[0].timestamp}`, trace });
  }
  return out;
}

/** One quiet line for a turn: "Used add_task, read_file · 3.2 s". */
export function traceSummary(trace: ActivityEvent[]): string {
  const tools: string[] = [];
  let failed = false;
  for (const e of trace) {
    const tool = e.detail?.tool;
    if (e.event_type === "tool_exec" && typeof tool === "string") {
      if (!tools.includes(tool)) tools.push(tool);
      if (e.detail?.status === "error") failed = true;
    }
    if (e.event_type === "llm_error") failed = true;
  }
  const start = time(trace[0]?.timestamp ?? "");
  const end = time(trace[trace.length - 1]?.timestamp ?? "");
  const secs = start && end ? (end - start) / 1000 : 0;
  const parts = [
    tools.length ? `Used ${tools.join(", ")}` : "Thought it through",
  ];
  if (secs >= 0.1)
    parts.push(`${secs < 10 ? secs.toFixed(1) : Math.round(secs)} s`);
  if (failed) parts.push("with errors");
  return parts.join(" · ");
}
