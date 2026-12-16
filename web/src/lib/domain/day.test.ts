import { expect, test } from "bun:test";
import type { Task } from "../api/types.ts";
import { parseDay } from "./dates.ts";
import {
  consistency,
  focusCandidates,
  focusScore,
  isWon,
  leftOver,
  longestRun,
  winShare,
} from "./day.ts";

const day = "2026-12-16";
const at = (d: string, hours: number) =>
  parseDay(d).getTime() + hours * 3_600_000;
const task = (id: string, patch: Partial<Task> = {}): Task => ({
  id,
  title: id,
  rank: id,
  priority: "none",
  status: "todo",
  reminders: [],
  tagIds: [],
  postponed: [],
  focus: [],
  createdAt: 0,
  updatedAt: 0,
  ...patch,
});

test("a day needs the focus target, or every focus task when fewer are set", () => {
  const done = { status: "done" as const, closedAt: at(day, 10), focus: [day] };
  const two = [task("a", done), task("b", { focus: [day] })];
  expect(focusScore(two, day, 2)).toMatchObject({
    done: 1,
    needed: 2,
    reached: false,
    remaining: 1,
  });
  expect(focusScore([...two, task("c", done)], day, 2).reached).toBe(true);
  expect(focusScore([task("a", done)], day, 2)).toMatchObject({
    needed: 1,
    reached: true,
  });
});

test("a focus task done after its day doesn't count for it", () => {
  const late = task("a", {
    status: "done",
    closedAt: at("2026-12-17", 9),
    focus: [day],
  });
  expect(focusScore([late], day, 1).reached).toBe(false);
});

test("a day is won once habits and focus both reach their targets", () => {
  const focus = focusScore([task("a", { focus: [day] })], day, 2);
  expect(isWon({ total: 4, remaining: 0 }, focus)).toBe(false);
  expect(isWon({ total: 0, remaining: 0 }, focusScore([], day, 2))).toBe(false);
  expect(isWon({ total: 4, remaining: 0 }, focusScore([], day, 2))).toBe(true);
  expect(winShare({ done: 3, required: 3 }, focus)).toBe(0.75);
});

test("yesterday's open focus tasks are offered first, never carried on their own", () => {
  const yesterday = "2026-12-15";
  const left = task("left", { focus: [yesterday] });
  const due = task("due", { dueOn: day, priority: "high" });
  const tasks = [due, left, task("someday")];
  expect(leftOver(tasks, day).map((t) => t.id)).toEqual(["left"]);
  expect(left.focus).not.toContain(day);
  expect(focusCandidates(tasks, day).map((t) => t.id)).toEqual(["left", "due"]);
});

test("consistency counts won days in a rolling window and keeps the best one", () => {
  const results = [true, true, null, false, true, true, true, false];
  const c = consistency(results, 4);
  expect(c).toMatchObject({
    won: 3,
    days: 3,
    previous: { won: 2, days: 3 },
    best: 3,
  });
  expect(longestRun(results)).toBe(3);
});

test("today counts once it is won, not while it is still going", () => {
  expect(consistency([true, false], 30)).toMatchObject({ won: 1, days: 1 });
  expect(consistency([true, true], 30)).toMatchObject({ won: 2, days: 2 });
});

test("tasks due for the day are all offered before important ones from other days", () => {
  const important = Array.from({ length: 8 }, (_, i) =>
    task(`later${i}`, { priority: "high", dueOn: "2026-12-20" }),
  );
  const tasks = [
    ...important,
    task("overdue", { dueOn: "2026-12-14" }),
    task("today", { dueOn: day }),
  ];
  const ids = focusCandidates(tasks, day).map((t) => t.id);
  expect(ids.slice(0, 2)).toEqual(["overdue", "today"]);
  expect(ids).toHaveLength(8);
});

test("tasks planned for the next two days fill the room after what is due", () => {
  const tasks = [
    task("due", { dueOn: day }),
    task("tomorrow", { dueOn: "2026-12-17" }),
    task("in two days", { dueOn: "2026-12-18" }),
    task("next week", { dueOn: "2026-12-23" }),
    task("undated"),
  ];
  expect(focusCandidates(tasks, day).map((t) => t.id)).toEqual([
    "due",
    "tomorrow",
    "in two days",
  ]);
});
