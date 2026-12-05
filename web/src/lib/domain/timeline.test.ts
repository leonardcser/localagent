import { describe, expect, test } from "bun:test";
import {
  buildTimeline,
  isNoise,
  type RawItem,
  traceSummary,
} from "./timeline.ts";

const msg = (
  role: "user" | "assistant",
  content: string,
  timestamp: string,
): RawItem => ({
  type: "message",
  role,
  content,
  timestamp,
});
const tool = (name: string, timestamp: string): RawItem => ({
  type: "activity",
  event_type: "tool_exec",
  message: `${name} - success`,
  detail: { tool: name, status: "success" },
  timestamp,
});

describe("isNoise", () => {
  test("drops heartbeat acks and empty replies", () => {
    expect(isNoise("HEARTBEAT_OK")).toBe(true);
    expect(isNoise("  **HEARTBEAT_OK**  ")).toBe(true);
    expect(isNoise("")).toBe(true);
    expect(isNoise("No message sent. Context check: ...")).toBe(true);
    expect(isNoise("Morning flag: Insurance is overdue")).toBe(false);
  });
});

describe("buildTimeline", () => {
  test("separates days and attaches the trace to the reply", () => {
    const out = buildTimeline([
      msg("user", "add milk", "2026-12-05T10:00:00+01:00"),
      tool("add_task", "2026-12-05T10:00:01+01:00"),
      msg("assistant", "Added.", "2026-12-05T10:00:03+01:00"),
      msg("assistant", "Morning!", "2026-12-06T09:00:00+01:00"),
    ]);
    expect(out.map((e) => e.kind)).toEqual([
      "day",
      "user",
      "reply",
      "day",
      "card",
    ]);
    const reply = out[2];
    expect(reply.kind === "reply" && reply.trace.length).toBe(1);
  });

  test("collapses identical consecutive cards and hides noise", () => {
    const out = buildTimeline([
      msg("assistant", "Pay rent", "2026-12-06T09:00:00+01:00"),
      msg("assistant", "HEARTBEAT_OK", "2026-12-06T09:00:06+01:00"),
      msg("assistant", "Pay rent", "2026-12-06T09:00:12+01:00"),
      msg("assistant", "Pay rent ", "2026-12-06T09:00:18+01:00"),
    ]);
    const cards = out.filter((e) => e.kind === "card");
    expect(cards).toHaveLength(1);
    expect(cards[0].kind === "card" && cards[0].count).toBe(3);
  });

  test("renders raw errors as error rows", () => {
    const out = buildTimeline([
      msg("user", "hi", "2026-12-06T09:00:00+01:00"),
      msg(
        "assistant",
        "Error processing message: LLM call failed: 404",
        "2026-12-06T09:00:01+01:00",
      ),
    ]);
    expect(out[2].kind).toBe("error");
  });

  test("keeps the activity of an unfinished turn", () => {
    const out = buildTimeline([
      msg("user", "hi", "2026-12-06T09:00:00+01:00"),
      tool("read_file", "2026-12-06T09:00:01+01:00"),
    ]);
    expect(out[out.length - 1].kind).toBe("trace");
  });
});

describe("traceSummary", () => {
  test("lists tools once with the duration", () => {
    const items = [
      tool("add_task", "2026-12-06T09:00:00Z"),
      tool("add_task", "2026-12-06T09:00:01Z"),
      tool("read_file", "2026-12-06T09:00:03.2Z"),
    ];
    expect(traceSummary(items as never)).toBe(
      "Used add_task, read_file · 3.2 s",
    );
  });
});
