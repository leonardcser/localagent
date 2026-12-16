import { describe, expect, test } from "bun:test";
import type { MessageSource } from "#lib/api/types.ts";
import {
  buildTimeline,
  fromMessage,
  type RawItem,
  traceSteps,
  traceSummary,
  traceText,
} from "./timeline.ts";

let nextId = 1;
const msg = (
  source: MessageSource,
  content: string,
  timestamp: string,
): RawItem => ({
  type: "message",
  id: nextId++,
  role: source === "user" ? "user" : "assistant",
  source,
  content,
  media: [],
  timestamp,
});
const tool = (name: string, timestamp: string): RawItem => ({
  type: "activity",
  event_type: "tool_exec",
  message: `${name} - success`,
  detail: { tool: name, status: "success" },
  timestamp,
});

describe("buildTimeline", () => {
  test("separates days and attaches the trace to the reply", () => {
    const out = buildTimeline([
      msg("user", "add milk", "2026-12-05T10:00:00+01:00"),
      tool("add_task", "2026-12-05T10:00:01+01:00"),
      msg("reply", "Added.", "2026-12-05T10:00:03+01:00"),
      msg("heartbeat", "Morning!", "2026-12-05T10:01:00+01:00"),
      msg("reminder", "Pay rent", "2026-12-06T09:00:00+01:00"),
    ]);
    expect(out.map((e) => e.kind)).toEqual([
      "day",
      "user",
      "reply",
      "card",
      "day",
      "card",
    ]);
    const reply = out[2];
    expect(reply.kind === "reply" && reply.trace.length).toBe(1);
  });

  test("collapses identical consecutive cards and keeps their ids", () => {
    const out = buildTimeline([
      msg("cron", "Pay rent", "2026-12-06T09:00:00+01:00"),
      msg("heartbeat", "Pay rent ", "2026-12-06T09:00:18+01:00"),
    ]);
    const cards = out.filter((e) => e.kind === "card");
    expect(cards).toHaveLength(1);
    const card = cards[0];
    expect(card.kind === "card" && card.count).toBe(2);
    expect(card.kind === "card" && card.ids.length).toBe(2);
  });

  test("renders system messages as error rows", () => {
    const out = buildTimeline([
      msg("user", "hi", "2026-12-06T09:00:00+01:00"),
      msg(
        "system",
        "Error processing message: LLM call failed: 404",
        "2026-12-06T09:00:01+01:00",
      ),
    ]);
    expect(out[2].kind).toBe("error");
  });

  test("puts a server message's activity before it", () => {
    const items = fromMessage({
      id: 7,
      ts: "2026-12-06T09:00:03+01:00",
      role: "assistant",
      source: "reply",
      content: "Done",
      dismissed: false,
      activity: [
        {
          event_type: "tool_exec",
          timestamp: "2026-12-06T09:00:01+01:00",
          message: "add_task - success",
          detail: { tool: "add_task" },
        },
      ],
    });
    const out = buildTimeline(items);
    const reply = out[out.length - 1];
    expect(reply.key).toBe("m7");
    expect(reply.kind === "reply" && reply.trace.length).toBe(1);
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

describe("traceSteps", () => {
  test("keeps reasoning and tools in turn order", () => {
    const turn = (reasoning: string) => ({
      event_type: "llm_turn",
      timestamp: "2026-12-06T09:00:00Z",
      message: "",
      detail: { reasoning },
    });
    const steps = traceSteps([
      turn("Check the list first."),
      tool("list_tasks", "2026-12-06T09:00:01Z"),
      turn("  "),
    ] as never);
    expect(steps.map((s) => s.kind)).toEqual(["thought", "tool"]);
  });

  test("is empty for a turn that answered straight away", () => {
    const steps = traceSteps([
      {
        event_type: "llm_turn",
        timestamp: "2026-12-06T09:00:00Z",
        message: "",
        detail: {},
      },
      {
        event_type: "complete",
        timestamp: "2026-12-06T09:00:01Z",
        message: "",
      },
    ] as never);
    expect(steps).toEqual([]);
  });
});

describe("traceText", () => {
  test("keeps what fits on a line and nests the rest", () => {
    const params = {
      items: [
        { action: "create", title: "Buy milk", due: "2026-12-17" },
        { action: "create", title: "Buy eggs", due: "2026-12-17" },
      ],
    };
    expect(traceText(params)).toBe(
      [
        "{",
        '  "items": [',
        '    {"action": "create", "title": "Buy milk", "due": "2026-12-17"},',
        '    {"action": "create", "title": "Buy eggs", "due": "2026-12-17"}',
        "  ]",
        "}",
      ].join("\n"),
    );
    expect(traceText('{"ok":true}')).toBe('{"ok": true}');
    expect(traceText("items[0]: invalid day")).toBe("items[0]: invalid day");
  });
});
