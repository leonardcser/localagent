import { expect, test } from "bun:test";
import type { ActivityEvent } from "#lib/api/types.ts";
import { shownIn } from "./shown.ts";

const call = (
  tool: string,
  status: string,
  params: unknown,
): ActivityEvent => ({
  event_type: "tool_exec",
  timestamp: "2026-12-16T12:00:00Z",
  message: `${tool}: ${status}`,
  detail: { tool, status, params },
});

test("only successful show calls are drawn, in order", () => {
  expect(
    shownIn([
      call("tasks", "success", { items: [] }),
      call("show", "error", { kind: "tasks", ids: ["gone"] }),
      call("show", "success", {
        kind: "tasks",
        ids: ["a", "b"],
        title: "Today",
      }),
      call("show", "success", { kind: "habits" }),
      call("show", "success", { kind: "notes", ids: ["n"] }),
    ]),
  ).toEqual([
    { kind: "tasks", ids: ["a", "b"], day: undefined, title: "Today" },
    { kind: "habits", ids: [], day: undefined, title: undefined },
  ]);
});
