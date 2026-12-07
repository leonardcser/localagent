import { describe, expect, test } from "bun:test";
import type { Task } from "#lib/api/types.ts";
import { scopeGroups } from "./taskQuery.ts";
import {
  areasOf,
  defaultView,
  matchesFilter,
  parseView,
  sortRules,
} from "./taskView.ts";

const task = (id: string, extra: Partial<Task> = {}): Task => ({
  id,
  title: id,
  status: "todo",
  flagged: false,
  order: 0,
  createdAtMs: 0,
  updatedAtMs: 0,
  ...extra,
});

describe("matchesFilter", () => {
  const school = task("a", { tags: ["heig::s7"], flagged: true });
  const loose = task("b");
  const all = { area: null, flagged: false };

  test("area keeps tasks tagged in it or below", () => {
    expect(matchesFilter(school, { ...all, area: "heig" })).toBe(true);
    expect(matchesFilter(loose, { ...all, area: "heig" })).toBe(false);
  });

  test("no area keeps untagged tasks", () => {
    expect(matchesFilter(loose, { ...all, area: "" })).toBe(true);
    expect(matchesFilter(school, { ...all, area: "" })).toBe(false);
  });

  test("flagged only", () => {
    expect(matchesFilter(school, { ...all, flagged: true })).toBe(true);
    expect(matchesFilter(loose, { ...all, flagged: true })).toBe(false);
  });

  test("areas are top-level tags", () => {
    expect(areasOf([school, task("c", { tags: ["home", "heig"] })])).toEqual([
      "heig",
      "home",
    ]);
  });
});

test("sorts keep the user's order among ties", () => {
  const list = [
    task("late", { due: "2026-12-09", order: 0 }),
    task("second", { due: "2026-12-08", order: 2 }),
    task("first", { due: "2026-12-08", order: 1 }),
    task("undated", { order: -5 }),
  ];
  const [group] = scopeGroups(
    list,
    { list: "anytime" },
    "2026-12-07",
    new Set(),
    sortRules.due,
  );
  expect(group.tasks.map((t) => t.id)).toEqual([
    "first",
    "second",
    "late",
    "undated",
  ]);
});

test("stored options fall back to defaults", () => {
  expect(parseView(null)).toEqual(defaultView);
  expect(parseView("not json")).toEqual(defaultView);
  expect(parseView('{"sort":"bogus","area":"heig","flagged":true}')).toEqual({
    sort: "default",
    area: "heig",
    flagged: true,
  });
});
