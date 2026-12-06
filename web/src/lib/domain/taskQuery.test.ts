import { describe, expect, test } from "bun:test";
import type { Task } from "#lib/api/types.ts";
import {
  agenda,
  boardColumns,
  flatten,
  monthTitle,
  scopeGroups,
  searchTasks,
} from "./taskQuery.ts";

const today = "2026-12-06";
let n = 0;
function task(p: Partial<Task>): Task {
  const flagged = p.flagged ?? false;
  n++;
  return {
    id: `t${n}`,
    title: `Task ${n}`,
    status: "todo",
    order: n,
    createdAtMs: n,
    updatedAtMs: n,
    ...p,
    flagged,
  };
}

describe("scopeGroups", () => {
  const overdue = task({ title: "Late", due: "2026-12-01" });
  const due = task({ title: "Now", due: today });
  const flagged = task({ title: "Flag", due: today, flagged: true });
  const later = task({ title: "Later", due: "2026-12-20" });
  const undated = task({ title: "Someday", tags: ["heig::s7"] });
  const doing = task({ title: "Doing", status: "doing" });
  const done = task({
    title: "Done",
    status: "done",
    doneAtMs: new Date(2026, 11, 5, 10).getTime(),
  });
  const parent = task({ title: "Parent" });
  const child = task({ title: "Child", parentId: parent.id, due: today });
  const all = [
    overdue,
    due,
    flagged,
    later,
    undated,
    doing,
    done,
    parent,
    child,
  ];

  test("today splits overdue and puts flagged first", () => {
    const groups = scopeGroups(all, { list: "today" }, today);
    expect(groups.map((g) => g.key)).toEqual(["overdue", "today"]);
    expect(groups[1].tasks.map((t) => t.title)).toEqual([
      "Flag",
      "Now",
      "Child",
    ]);
  });

  test("subtasks show only when their parent is not listed", () => {
    const rows = flatten(scopeGroups(all, { list: "anytime" }, today));
    expect(rows.map((t) => t.title)).not.toContain("Child");
    expect(rows.map((t) => t.title)).toContain("Doing");
  });

  test("inbox holds undated open top-level tasks", () => {
    const rows = flatten(scopeGroups(all, { list: "inbox" }, today));
    expect(rows.map((t) => t.title).sort()).toEqual([
      "Doing",
      "Parent",
      "Someday",
    ]);
  });

  test("anytime groups by area, untagged first", () => {
    const groups = scopeGroups(all, { list: "anytime" }, today);
    expect(groups.map((g) => g.title)).toEqual(["", "heig"]);
  });

  test("areas include nested tags", () => {
    const rows = flatten(scopeGroups(all, { area: "heig" }, today));
    expect(rows.map((t) => t.title)).toEqual(["Someday"]);
  });

  test("logbook groups by completion day", () => {
    const groups = scopeGroups(all, { list: "logbook" }, today);
    expect(groups[0].title).toBe("Yesterday");
  });

  test("just completed tasks can stay in place", () => {
    const fresh = { ...due, status: "done" as const };
    const rows = flatten(
      scopeGroups([fresh], { list: "today" }, today, new Set([due.id])),
    );
    expect(rows).toHaveLength(1);
  });
});

describe("agenda", () => {
  test("overdue, seven days, then months", () => {
    const groups = agenda(
      [
        task({ due: "2026-12-01" }),
        task({ due: "2026-12-08" }),
        task({ due: "2026-12-20" }),
        task({ due: "2027-01-03" }),
        task({ due: "2027-01-30" }),
      ],
      today,
    );
    expect(groups.map((g) => g.key)).toEqual([
      "overdue",
      "2026-12-06",
      "2026-12-07",
      "2026-12-08",
      "2026-12-09",
      "2026-12-10",
      "2026-12-11",
      "2026-12-12",
      "2026-12",
      "2027-01",
    ]);
    expect(groups[3].tasks).toHaveLength(1);
    expect(groups[1].title).toBe("Today");
    expect(groups.at(-2)?.title).toBe("Later in December");
    expect(groups.at(-1)?.tasks).toHaveLength(2);
    expect(groups.at(-1)?.showDate).toBe(true);
  });

  test("month titles get a year only when far away", () => {
    expect(monthTitle("2027-01-03", today)).toBe("January");
    expect(monthTitle("2028-03-01", today)).toBe("March 2028");
  });
});

describe("searchTasks", () => {
  test("open before done, exact before fuzzy", () => {
    const all = [
      task({ title: "Pay insurance bill", status: "done" }),
      task({ title: "Repay loan" }),
      task({ title: "Pay" }),
      task({ title: "Paying guests" }),
      task({ title: "Pay", status: "done" }),
      task({ title: "Plan a year" }),
    ];
    expect(
      searchTasks(all, "pay").map((t) => `${t.title}:${t.status}`),
    ).toEqual([
      "Pay:todo",
      "Paying guests:todo",
      "Repay loan:todo",
      "Plan a year:todo",
      "Pay:done",
      "Pay insurance bill:done",
    ]);
  });

  test("past runs of a repeating task show once", () => {
    const all = [
      task({ title: "Water plants", recurrence: "weekly" }),
      task({ title: "Water plants", status: "done" }),
      task({ title: "Water plants", status: "done" }),
    ];
    expect(
      searchTasks(all, "water").map((t) => `${t.title}:${t.status}`),
    ).toEqual(["Water plants:todo", "Water plants:done"]);
  });
});

describe("boardColumns", () => {
  test("splits by status and keeps a week of done tasks", () => {
    const now = new Date(2026, 11, 6, 9).getTime();
    const cols = boardColumns(
      [
        task({ title: "a" }),
        task({ title: "b", status: "doing" }),
        task({ title: "c", status: "done", doneAtMs: now }),
        task({ title: "d", status: "done", doneAtMs: now - 30 * 86_400_000 }),
      ],
      { list: "anytime" },
      today,
    );
    expect(cols.map((c) => c.tasks.map((t) => t.title))).toEqual([
      ["a"],
      ["b"],
      ["c"],
    ]);
  });
});
