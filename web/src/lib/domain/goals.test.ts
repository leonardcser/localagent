import { expect, test } from "bun:test";
import type { Goal, Session, Task } from "../api/types.ts";
import {
  avoidance,
  forGoal,
  pace,
  period,
  periodLabel,
  progress,
  shiftPeriod,
  smart,
} from "./goals.ts";

const goal = (patch: Partial<Goal> = {}): Goal => ({
  id: "g",
  title: "Run",
  icon: "footprints",
  horizon: "month",
  startOn: "2026-12-01",
  endOn: "2027-01-01",
  measure: "number",
  target: 31,
  unit: "km",
  stretch: false,
  status: "active",
  rank: "a",
  days: {},
  createdAt: 0,
  updatedAt: 0,
  ...patch,
});

test("periods follow their horizon, weeks from Monday", () => {
  expect(period("week", "2026-12-16")).toEqual({
    startOn: "2026-12-14",
    endOn: "2026-12-21",
  });
  expect(period("quarter", "2026-12-16")).toEqual({
    startOn: "2026-10-01",
    endOn: "2027-01-01",
  });
  expect(shiftPeriod("month", "2026-12-01", 1)).toEqual({
    startOn: "2027-01-01",
    endOn: "2027-02-01",
  });
  expect(periodLabel("week", "2026-12-21", "2026-12-28", "2026-12-16")).toBe(
    "Next week",
  );
  expect(periodLabel("quarter", "2026-10-01", "2027-01-01")).toBe("Q4 2026");
});

test("pace reads as ahead or something to catch up, never behind", () => {
  // Day 16 of 31: an even pace is 16 km.
  const today = "2026-12-16";
  const at = (km: number) => {
    const g = goal({ days: { "2026-12-02": km } });
    return pace(g, progress(g, []), today);
  };
  expect(at(16)).toBe("On pace");
  expect(at(18)).toBe("2 days ahead");
  expect(at(10)).toBe("6 km to catch up");
  expect(
    pace(
      goal({ measure: "done", target: undefined }),
      { done: 0, total: 1, share: 0 },
      today,
    ),
  ).toBeNull();
});

test("a tasks goal counts subtasks through their parent, cancelled ones left out", () => {
  const t = (id: string, patch: Partial<Task>): Task => ({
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
  const tasks = [
    t("p", { goalId: "g" }),
    t("s", { parentId: "p", status: "done" }),
    t("x", { goalId: "g", status: "cancelled" }),
  ];
  expect(progress(goal({ measure: "tasks" }), tasks)).toMatchObject({
    done: 1,
    total: 2,
  });
  const session = (patch: Partial<Session>): Session => ({
    id: "s",
    startAt: 0,
    createdAt: 0,
    updatedAt: 0,
    ...patch,
  });
  const byId = new Map(tasks.map((x) => [x.id, x]));
  expect(forGoal("g", session({ taskId: "s" }), byId, [])).toBe(true);
  expect(forGoal("g", session({ goalId: "other" }), byId, [])).toBe(false);
});

test("SMART lights up from what the goal says", () => {
  const plain = smart(goal({ measure: "done", target: undefined }), 0);
  expect(plain).toEqual({ S: false, M: false, A: false, R: false, T: true });
  const sharp = smart(
    goal({ doneWhen: "31 km logged", why: "Feel fit", plan: "Run at lunch" }),
    0,
  );
  expect(Object.values(sharp).every(Boolean)).toBe(true);
});

test("avoidance wording is noticed", () => {
  expect(avoidance("Stop snacking at night")).toBe(true);
  expect(avoidance("Walk after dinner")).toBe(false);
});
