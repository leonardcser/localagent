import { describe, expect, test } from "bun:test";
import type { Project, Tag, Task } from "#lib/api/types.ts";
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
  n++;
  return {
    id: `t${n}`,
    title: `Task ${n}`,
    status: "todo",
    rank: `a${String(n).padStart(3, "0")}`,
    createdAt: n,
    updatedAt: n,
    priority: "none",
    reminders: [],
    tagIds: [],
    postponed: [],
    focus: [],
    ...p,
  };
}

const tag = (id: string, name: string, parentId?: string): Tag => ({
  id,
  name,
  parentId,
  rank: "a0",
  path: name,
  createdAt: 0,
  updatedAt: 0,
});
const heig = tag("heig", "heig");
const s7 = tag("s7", "s7", "heig");
const tags = {
  area: (id: string) => (id === "heig" || id === "s7" ? heig : undefined),
  path: (id: string) => (id === "s7" ? "heig::s7" : id),
};

describe("scopeGroups", () => {
  const overdue = task({ title: "Late", dueOn: "2026-12-01" });
  const due = task({ title: "Now", dueOn: today });
  const urgent = task({ title: "Urgent", dueOn: today, priority: "high" });
  const submit = task({ title: "Submit", deadlineOn: "2026-12-08" });
  const distant = task({ title: "Thesis", deadlineOn: "2027-01-10" });
  const later = task({ title: "Later", dueOn: "2026-12-20" });
  const undated = task({ title: "Someday", tagIds: [s7.id] });
  const doing = task({ title: "Doing", status: "doing" });
  const done = task({
    title: "Done",
    status: "done",
    closedAt: new Date(2026, 11, 5, 10).getTime(),
  });
  const dropped = task({
    title: "Dropped",
    status: "cancelled",
    dueOn: today,
    closedAt: new Date(2026, 11, 6, 8).getTime(),
  });
  const parent = task({ title: "Parent" });
  const child = task({ title: "Child", parentId: parent.id, dueOn: today });
  const all = [
    overdue,
    due,
    urgent,
    submit,
    distant,
    later,
    undated,
    doing,
    done,
    dropped,
    parent,
    child,
  ];

  test("today asks about unfinished tasks, plans high priority first and shows near deadlines", () => {
    const groups = scopeGroups(all, { list: "today" }, today);
    expect(groups.map((g) => [g.key, g.tasks.map((t) => t.title)])).toEqual([
      ["triage", ["Late"]],
      ["today", ["Urgent", "Now", "Child"]],
      ["deadlines", ["Submit"]],
    ]);
    expect(groups[0].triage).toBe(true);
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

  test("groups by area, untagged first", () => {
    const groups = scopeGroups(all, { list: "anytime" }, today, {
      group: "area",
      tags,
    });
    expect(groups.map((g) => g.title)).toEqual(["", "heig"]);
  });

  test("groups by priority, highest first, each sorted by the view", () => {
    const low = task({ title: "Low", priority: "low" });
    const groups = scopeGroups(
      [parent, due, low, urgent],
      { list: "anytime" },
      today,
      { group: "priority" },
    );
    expect(groups.map((g) => [g.title, g.tasks.map((t) => t.title)])).toEqual([
      ["High priority", ["Urgent"]],
      ["Low priority", ["Low"]],
      ["No priority", ["Now", "Parent"]],
    ]);
    expect(groups[0].drop?.(low)).toEqual({ priority: "high" });
  });

  test("groups by project title, tasks without one first", () => {
    const project = (id: string, title: string): Project => ({
      id,
      title,
      icon: "work",
      status: "active",
      createdAt: 0,
      updatedAt: 0,
    });
    const byId = new Map(
      [project("p1", "Website"), project("p2", "garden")].map((p) => [p.id, p]),
    );
    const groups = scopeGroups(
      [
        task({ title: "Deploy", projectId: "p1" }),
        task({ title: "Plant", projectId: "p2" }),
        task({ title: "Loose" }),
      ],
      { list: "anytime" },
      today,
      { group: "project", projectOf: (t) => byId.get(t.projectId ?? "") },
    );
    expect(groups.map((g) => [g.title, g.tasks.map((t) => t.title)])).toEqual([
      ["", ["Loose"]],
      ["garden", ["Plant"]],
      ["Website", ["Deploy"]],
    ]);
    expect(groups[0].drop?.(groups[1].tasks[0])).toEqual({ projectId: null });
  });

  test("areas include nested tags", () => {
    const scope = { area: heig.id, within: new Set([heig.id, s7.id]) };
    const rows = flatten(scopeGroups(all, scope, today));
    expect(rows.map((t) => t.title)).toEqual(["Someday"]);
  });

  test("logbook groups done and cancelled tasks by the day they closed", () => {
    const groups = scopeGroups(all, { list: "logbook" }, today);
    expect(groups.map((g) => [g.title, g.tasks.map((t) => t.title)])).toEqual([
      ["Today", ["Dropped"]],
      ["Yesterday", ["Done"]],
    ]);
  });

  test("just completed tasks can stay in place", () => {
    const fresh = { ...due, status: "done" as const };
    const rows = flatten(
      scopeGroups([fresh], { list: "today" }, today, {
        keep: new Set([due.id]),
      }),
    );
    expect(rows).toHaveLength(1);
  });
});

describe("agenda", () => {
  test("unfinished, seven days, then months; a task without a plan shows on its deadline", () => {
    const groups = agenda(
      [
        task({ dueOn: "2026-12-01" }),
        task({ dueAt: new Date(2026, 11, 8, 9, 30).getTime() }),
        task({ deadlineOn: "2026-12-09" }),
        task({ dueOn: "2026-12-20" }),
        task({ dueOn: "2027-01-03" }),
        task({ dueOn: "2027-01-30" }),
      ],
      today,
    );
    expect(groups.map((g) => g.key)).toEqual([
      "triage",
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
    expect(groups[4].tasks).toHaveLength(1);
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

  test("notes and tag paths match too", () => {
    const all = [
      task({ title: "Call", notes: "about the lease" }),
      task({ title: "Read", tagIds: [s7.id] }),
    ];
    expect(searchTasks(all, "lease").map((t) => t.title)).toEqual(["Call"]);
    expect(searchTasks(all, "s7", 50, tags.path).map((t) => t.title)).toEqual([
      "Read",
    ]);
  });

  test("past runs of a repeating task show once", () => {
    const all = [
      task({ title: "Water plants", rrule: "FREQ=WEEKLY", repeatFrom: "due" }),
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
        task({ title: "c", status: "done", closedAt: now }),
        task({ title: "d", status: "done", closedAt: now - 30 * 86_400_000 }),
        task({ title: "e", status: "cancelled", closedAt: now }),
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
