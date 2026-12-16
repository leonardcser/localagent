import { expect, test } from "bun:test";
import { change, linePath } from "./plot.ts";

const week = {
  day: "2026-01-01",
  due: 10,
  done: 7,
  scheduled: 3600000,
  completed: 4,
  kept: 0,
  broken: 0,
  focus: 0,
  focusDone: 0,
};

test("period changes distinguish points from counts and skip sparse baselines", () => {
  expect(change({ ...week, done: 8 }, week, "habits")).toEqual({
    up: true,
    short: "10 pts",
    long: "10 percentage points higher",
  });
  expect(change(week, { ...week, due: 0, done: 0 }, "habits")).toBeNull();
  expect(change(week, { ...week, completed: 5 }, "tasks")).toEqual({
    up: false,
    short: "1",
    long: "1 fewer task",
  });
  expect(change({ ...week, scheduled: 5400000 }, week, "time")?.long).toBe(
    "30m more",
  );
});

test("days without observations split the line", () => {
  expect(linePath([4, 4, null, 4, 4], 4).match(/M/g)).toHaveLength(2);
});
