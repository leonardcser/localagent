import { describe, expect, test } from "bun:test";
import type { Task } from "#lib/api/types.ts";
import {
  byRules,
  clampSlot,
  noRules,
  rankBeside,
  reorder,
  slots,
} from "./ordering.ts";

const task = (id: string, rank: string, extra: Partial<Task> = {}): Task => ({
  id,
  title: id,
  status: "todo",
  priority: "none",
  rank,
  reminders: [],
  tagIds: [],
  postponed: [],
  focus: [],
  createdAt: 0,
  updatedAt: 0,
  ...extra,
});

// A view sorted by the rules: one high-priority task, three undated equals.
const urgent = task("f", "a4", { priority: "high" });
const a = task("a", "a1");
const b = task("b", "a2");
const c = task("c", "a3");
const ranks = [urgent, a, b, c].map((t) => t.rank);

describe("slots", () => {
  test("keeps a task among the tasks its rules rank equal", () => {
    expect(slots([urgent, a, b, c], task("x", "a9"), byRules)).toEqual([1, 4]);
    expect(clampSlot([urgent, a, b, c], task("x", "a9"), 0, byRules)).toBe(1);
  });

  test("lets a task with no equals stay where the rules put it", () => {
    const dated = task("d", "a9", { dueOn: "2026-12-07" });
    expect(slots([urgent, a, b], dated, byRules)).toEqual([1, 1]);
  });
});

describe("reorder", () => {
  test("puts a task right after its new neighbor", () => {
    expect(reorder([urgent, a, b], c, 2, byRules, ranks)).toBe("a1V");
  });

  test("moves past the ends of its equals without landing on another sibling", () => {
    // f ranks after c among siblings, so a goes between c and f.
    expect(reorder([urgent, b, c], a, 3, byRules, ranks)).toBe("a3V");
    expect(reorder([a, b], c, 0, noRules, ranks)).toBe("a0");
  });

  test("changes nothing when the task stays", () => {
    expect(reorder([a, b], c, 2, noRules, ranks)).toBeNull();
  });
});

test("rankBeside appends after every rank", () => {
  expect(rankBeside([])).toBe("a0");
  expect(rankBeside(["a0", "a1"])).toBe("a2");
});
