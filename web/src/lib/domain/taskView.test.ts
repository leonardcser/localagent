import { describe, expect, test } from "bun:test";
import type { Tag, Task } from "#lib/api/types.ts";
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
  priority: "none",
  rank: "a0",
  reminders: [],
  tagIds: [],
  postponed: [],
  focus: [],
  createdAt: 0,
  updatedAt: 0,
  ...extra,
});

const tag = (id: string, rank: string, parentId?: string): Tag => ({
  id,
  name: id,
  parentId,
  rank,
  path: id,
  createdAt: 0,
  updatedAt: 0,
});
const tagList = [tag("home", "a0"), tag("heig", "a1"), tag("s7", "a0", "heig")];
const tags = {
  area: (id: string) =>
    tagList.find((t) => t.id === (id === "s7" ? "heig" : id)),
  path: (id: string) => id,
};

describe("matchesFilter", () => {
  const school = task("a", { tagIds: ["s7"], priority: "high" });
  const loose = task("b");
  const all = { area: null, high: false };

  test("area keeps tasks tagged in it or below", () => {
    expect(matchesFilter(school, { ...all, area: "heig" }, tags)).toBe(true);
    expect(matchesFilter(loose, { ...all, area: "heig" }, tags)).toBe(false);
  });

  test("no area keeps untagged tasks", () => {
    expect(matchesFilter(loose, { ...all, area: "" }, tags)).toBe(true);
    expect(matchesFilter(school, { ...all, area: "" }, tags)).toBe(false);
  });

  test("high priority only", () => {
    expect(matchesFilter(school, { ...all, high: true }, tags)).toBe(true);
    expect(matchesFilter(loose, { ...all, high: true }, tags)).toBe(false);
  });

  test("areas are top-level tags in the user's order", () => {
    const areas = areasOf(
      [school, task("c", { tagIds: ["heig", "home"] })],
      tags,
    );
    expect(areas.map((a) => a.id)).toEqual(["home", "heig"]);
  });
});

test("sorts keep the user's order among ties", () => {
  const list = [
    task("late", { dueOn: "2026-12-09", rank: "a0" }),
    task("second", { dueOn: "2026-12-08", rank: "a2" }),
    task("first", { dueOn: "2026-12-08", rank: "a1" }),
    task("undated", { rank: "Zz" }),
  ];
  const [group] = scopeGroups(list, { list: "anytime" }, "2026-12-07", {
    rules: sortRules.due,
  });
  expect(group.tasks.map((t) => t.id)).toEqual([
    "first",
    "second",
    "late",
    "undated",
  ]);
});

test("stored options fall back to the page's defaults", () => {
  const defaults = { ...defaultView, group: "area" as const };
  expect(parseView(null, defaults)).toEqual(defaults);
  expect(parseView("not json", defaults)).toEqual(defaults);
  expect(
    parseView('{"sort":"bogus","area":"heig","high":true}', defaults),
  ).toEqual({ group: "area", sort: "priority", area: "heig", high: true });
  expect(parseView('{"group":"none"}', defaults).group).toBe("none");
});
