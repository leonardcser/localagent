// Turns the raw chat history (messages and activity events, oldest first)
// into what the Agent page shows: day separators, the user's messages, the
// agent's replies with their tool trace, and agent-initiated messages
// (reminders, heartbeat, cron) as compact cards. The server already drops
// noise and repeats; identical cards that still meet are collapsed.

import type {
  ActivityEvent,
  ChatMessage,
  MessageSource,
} from "#lib/api/types.ts";
import { localDay } from "./dates.ts";

export type RawItem =
  | {
      type: "message";
      /** Missing while a message sent from this tab is in flight. */
      id?: number;
      role: "user" | "assistant";
      source: MessageSource;
      content: string;
      media: string[];
      timestamp: string;
      dismissed?: boolean;
      /** Sent from this tab, not yet picked up by the agent. */
      queued?: boolean;
    }
  | ({ type: "activity" } & ActivityEvent);

/** A server message as raw items: its turn's activity, then the message. */
export function fromMessage(m: ChatMessage): RawItem[] {
  return [
    ...(m.activity ?? []).map((a) => ({ type: "activity" as const, ...a })),
    {
      type: "message",
      id: m.id,
      role: m.role,
      source: m.source,
      content: m.content ?? "",
      media: m.media ?? [],
      timestamp: m.ts,
      dismissed: m.dismissed,
    },
  ];
}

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
      media: string[];
      timestamp: string;
      trace: ActivityEvent[];
    }
  | {
      kind: "card";
      key: string;
      /** Ids of the messages the card stands for. */
      ids: number[];
      source: MessageSource;
      content: string;
      media: string[];
      dismissed: boolean;
      timestamp: string;
      /** How many identical messages in a row this card stands for. */
      count: number;
      trace: ActivityEvent[];
    }
  | { kind: "error"; key: string; content: string; timestamp: string }
  /** A turn the user stopped after it acted. */
  | { kind: "stopped"; key: string; trace: ActivityEvent[] }
  /** Activity of a turn still in progress (no message yet). */
  | { kind: "trace"; key: string; trace: ActivityEvent[] };

function time(ts: string): number {
  const t = Date.parse(ts);
  return Number.isNaN(t) ? 0 : t;
}

export function buildTimeline(items: RawItem[]): Entry[] {
  const out: Entry[] = [];
  let lastDay = "";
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
    const key = item.type === "message" && item.id ? `m${item.id}` : `i${i}`;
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
        media: item.media,
        timestamp: item.timestamp,
        queued: item.queued ?? false,
      });
      trace = [];
      return;
    }
    const content = item.content;
    dayFor(item.timestamp);
    if (item.source === "system") {
      out.push({ kind: "error", key, content, timestamp: item.timestamp });
    } else if (item.source === "stopped") {
      out.push({ kind: "stopped", key, trace });
    } else if (item.source === "reply") {
      out.push({
        kind: "reply",
        key,
        content,
        media: item.media,
        timestamp: item.timestamp,
        trace,
      });
    } else {
      const prev = out[out.length - 1];
      if (
        prev?.kind === "card" &&
        item.media.length === 0 &&
        prev.content.trim() === content.trim()
      ) {
        prev.count++;
        prev.timestamp = item.timestamp;
        if (item.id) prev.ids.push(item.id);
        prev.dismissed &&= item.dismissed ?? false;
      } else {
        out.push({
          kind: "card",
          key,
          ids: item.id ? [item.id] : [],
          source: item.source,
          content,
          media: item.media,
          dismissed: item.dismissed ?? false,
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

/** A step of a turn worth showing: the model's reasoning or a tool call. */
export type TraceStep =
  | { kind: "thought"; text: string }
  | { kind: "tool"; event: ActivityEvent };

/** The steps of a turn in order; empty when it answered straight away. */
export function traceSteps(trace: ActivityEvent[]): TraceStep[] {
  const steps: TraceStep[] = [];
  for (const e of trace) {
    const reasoning = e.detail?.reasoning;
    if (
      e.event_type === "llm_turn" &&
      typeof reasoning === "string" &&
      reasoning.trim()
    )
      steps.push({ kind: "thought", text: reasoning.trim() });
    else if (e.event_type === "tool_exec" || e.event_type === "llm_error")
      steps.push({ kind: "tool", event: e });
  }
  return steps;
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

/**
 * Tool input or output for reading: JSON laid out with nesting, but anything
 * that fits on one line stays on one. Other text is shown as is.
 */
export function traceText(v: unknown): string {
  if (typeof v === "string") {
    try {
      return layout(JSON.parse(v), "");
    } catch {
      return v;
    }
  }
  return layout(v, "");
}

const WIDTH = 72;

/** JSON on one line, spaced like prose. */
function inline(v: unknown): string {
  if (Array.isArray(v)) return `[${v.map(inline).join(", ")}]`;
  if (typeof v === "object" && v !== null)
    return `{${Object.entries(v)
      .map(([k, x]) => `${JSON.stringify(k)}: ${inline(x)}`)
      .join(", ")}}`;
  return JSON.stringify(v) ?? "null";
}

function layout(v: unknown, indent: string, prefix = 0): string {
  const flat = inline(v);
  if (typeof v !== "object" || v === null) return flat;
  if (indent.length + prefix + flat.length <= WIDTH) return flat;
  const inner = `${indent}  `;
  const rows = Array.isArray(v)
    ? v.map((x) => inner + layout(x, inner))
    : Object.entries(v).map(([k, x]) => {
        const key = `${JSON.stringify(k)}: `;
        return inner + key + layout(x, inner, key.length);
      });
  if (!rows.length) return flat;
  const [open, close] = Array.isArray(v) ? ["[", "]"] : ["{", "}"];
  return `${open}\n${rows.join(",\n")}\n${indent}${close}`;
}
