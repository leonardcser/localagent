import { expect, test } from "bun:test";
import type { Session, Task } from "../api/types.ts";
import {
  accuracy,
  accuracyLabel,
  blocked,
  sameOwner,
  spent,
  timer,
} from "./sessions.ts";

const min = 60_000;
const s = (
  id: string,
  startAt: number,
  endAt?: number,
  taskId?: string,
): Session => ({
  id,
  startAt,
  endAt,
  taskId,
  createdAt: 0,
  updatedAt: 0,
});

test("time spent is clipped to the range and a running session counts until now", () => {
  const list = [s("a", 0, 30 * min), s("b", 50 * min)];
  expect(spent(list, 10 * min, 60 * min, 55 * min)).toBe(25 * min);
});

test("planned time counts timed blocks only", () => {
  const blocks = [
    { start: 0, end: 30 * min },
    { start: 0, end: 60 * min, startOn: "2026-01-01" },
  ];
  expect(blocked(blocks, 10 * min, 60 * min)).toBe(20 * min);
});

test("timers and estimates read plainly", () => {
  expect(timer(65_000)).toBe("1:05");
  expect(timer(3_723_000)).toBe("1:02:03");
  const done = (id: string, closedAt: number): Task => ({
    id,
    title: id,
    rank: id,
    priority: "none",
    status: "done",
    closedAt,
    estimateMinutes: 60,
    reminders: [],
    tagIds: [],
    postponed: [],
    focus: [],
    createdAt: 0,
    updatedAt: 0,
  });
  const effort: Record<string, number> = { a: 84 * min, b: 0, c: 30 * min };
  const a = accuracy(
    [done("a", 10), done("b", 10), done("c", 100)],
    0,
    50,
    (id) => effort[id] ?? 0,
  );
  expect(a).toMatchObject({ items: 1, ratio: 1.4 });
  expect(accuracyLabel(1.4)).toBe("takes 40% longer than planned");
  expect(accuracyLabel(1.05)).toBe("on estimate");
});

test("sessions are for the same thing by task, habit or goal, else by title", () => {
  expect(sameOwner({ taskId: "a", title: "old" }, { taskId: "a" })).toBe(true);
  expect(sameOwner({ taskId: "a" }, { habitId: "a" })).toBe(false);
  expect(sameOwner({ title: "Reading" }, { title: "Reading" })).toBe(true);
  expect(sameOwner({ title: "Reading" }, {})).toBe(false);
  expect(sameOwner({}, { title: null })).toBe(true);
});
