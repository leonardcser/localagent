import { expect, test } from "bun:test";
import type { Task } from "#lib/api/types.ts";
import { slippedDays } from "./priority.ts";

test("a task slips once per day it was pushed back or left in focus", () => {
  const task = {
    postponed: ["2024-03-04", "2024-03-06"],
    focus: ["2024-03-05", "2024-03-06", "2024-03-07", "2024-03-08"],
  } as Task;
  // Today's focus, and tomorrow's, can still be done.
  expect(slippedDays(task, "2024-03-07")).toEqual([
    "2024-03-04",
    "2024-03-05",
    "2024-03-06",
  ]);
});
