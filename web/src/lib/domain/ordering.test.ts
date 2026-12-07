import { describe, expect, test } from "bun:test";
import type { Task } from "#lib/api/types.ts";
import { byRules, clampSlot, noRules, reorder, slots } from "./ordering.ts";

const task = (id: string, order: number, extra: Partial<Task> = {}): Task => ({
  id,
  title: id,
  status: "todo",
  flagged: false,
  order,
  createdAtMs: 0,
  updatedAtMs: 0,
  ...extra,
});

// A view sorted by the rules: one flagged task, three undated equals.
const flagged = task("f", 5, { flagged: true });
const a = task("a", 1);
const b = task("b", 2);
const c = task("c", 3);

describe("slots", () => {
  test("keeps a task among the tasks its rules rank equal", () => {
    expect(slots([flagged, a, b, c], task("x", 9), byRules)).toEqual([1, 4]);
    expect(clampSlot([flagged, a, b, c], task("x", 9), 0, byRules)).toBe(1);
  });

  test("lets a task with no equals stay where the rules put it", () => {
    const dated = task("d", 9, { due: "2026-12-07" });
    expect(slots([flagged, a, b], dated, byRules)).toEqual([1, 1]);
  });
});

describe("reorder", () => {
  test("puts a task between its new neighbors", () => {
    expect(reorder([flagged, a, b], c, 2, byRules)).toEqual([
      { id: "c", order: 1.5 },
    ]);
  });

  test("moves past the ends of its equals", () => {
    expect(reorder([flagged, b, c], a, 3, byRules)).toEqual([
      { id: "a", order: 4 },
    ]);
    expect(reorder([a, b], c, 0, noRules)).toEqual([{ id: "c", order: 0 }]);
  });

  test("changes nothing when the task stays", () => {
    expect(reorder([a, b], c, 2, noRules)).toEqual([]);
  });

  test("renumbers equals that share one order value", () => {
    const same = [task("p", 7), task("q", 7)];
    expect(reorder(same, task("r", 7), 1, noRules)).toEqual([
      { id: "r", order: 8 },
      { id: "q", order: 9 },
    ]);
  });
});
