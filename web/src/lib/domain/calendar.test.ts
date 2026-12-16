import { afterAll, beforeAll, describe, expect, test } from "bun:test";
import type { Entry, Occurrence, Task } from "../api/types.ts";
import {
  allDayByDay,
  buildItems,
  matchingOwners,
  segmentsByDay,
} from "../features/calendar/items.ts";
import {
  atMinutes,
  daysTouched,
  nextFree,
  formatMinutes,
  layoutOverlaps,
  minutesOn,
  monthGrid,
  parseMinutes,
  periodTitle,
  shiftAnchor,
  snap,
  spanLabel,
  startOfWeek,
  viewDays,
  weekDays,
} from "./calendar.ts";
import type { TrackedHabit } from "./habits.ts";

// DST cases need a zone with DST; Leo's is Europe/Zurich.
let zone: string | undefined;
beforeAll(() => {
  zone = process.env.TZ;
  process.env.TZ = "Europe/Zurich";
});
afterAll(() => {
  process.env.TZ = zone;
});

function eventAt(span: Partial<Entry>, occurrence: Partial<Occurrence>) {
  const entry: Entry = {
    id: "e",
    calendarId: "c",
    title: "Train",
    status: "confirmed",
    busy: true,
    reminders: [],
    tagIds: [],
    createdAt: 0,
    updatedAt: 0,
    ...span,
  };
  const o: Occurrence = {
    entryId: "e",
    start: 0,
    end: 0,
    title: "Train",
    ...occurrence,
  };
  return buildItems(
    [],
    new Map([["e", entry]]),
    [o],
    [],
    new Map(),
    () => true,
  );
}

test("an overnight event spans two days", () => {
  const days = ["2026-12-14", "2026-12-15"];
  const start = atMinutes(days[0], 1425);
  const end = atMinutes(days[1], 45);
  const items = eventAt({ startAt: start, endAt: end }, { start, end });
  expect(items[0]).toMatchObject({ title: "Train", done: false });
  const segments = segmentsByDay(items, days);
  expect(segments.get(days[0])?.[0]).toMatchObject({
    top: 1425,
    bottom: 1440,
    clippedEnd: true,
  });
  expect(segments.get(days[1])?.[0]).toMatchObject({
    top: 0,
    bottom: 45,
    clippedStart: true,
  });
});

test("an all-day event shows on each of its days, not on the hour grid", () => {
  const days = ["2026-12-14", "2026-12-15", "2026-12-16"];
  const span = { startOn: days[0], endOn: days[2] };
  const items = eventAt(span, {
    ...span,
    start: atMinutes(days[0], 0),
    end: atMinutes(days[2], 0),
  });
  const rows = allDayByDay(items);
  expect(rows.get(days[0])).toHaveLength(1);
  expect(rows.get(days[1])).toHaveLength(1);
  expect(rows.get(days[2]) ?? []).toHaveLength(0);
  expect(segmentsByDay(items, days).get(days[0]) ?? []).toHaveLength(0);
});

test("spans read as days and times", () => {
  const today = "2026-12-14";
  expect(
    spanLabel(
      { start: atMinutes(today, 540), end: atMinutes(today, 600) },
      today,
    ),
  ).toBe("Today, 09:00 – 10:00");
  expect(
    spanLabel(
      { start: 0, end: 0, startOn: "2026-12-18", endOn: "2026-12-20" },
      today,
    ),
  ).toBe("Friday 18 December – Saturday 19 December");
});

describe("weeks", () => {
  test("start on Monday or Sunday", () => {
    // 2026-12-06 is a Sunday.
    expect(startOfWeek("2026-12-06", 1)).toBe("2026-11-30");
    expect(startOfWeek("2026-12-06", 0)).toBe("2026-12-06");
    expect(startOfWeek("2026-11-30", 1)).toBe("2026-11-30");
    expect(startOfWeek("2026-12-05", 6)).toBe("2026-12-05");
  });
  test("cross year ends", () => {
    expect(weekDays("2027-01-01", 1)).toEqual([
      "2026-12-28",
      "2026-12-29",
      "2026-12-30",
      "2026-12-31",
      "2027-01-01",
      "2027-01-02",
      "2027-01-03",
    ]);
  });
  test("span DST changes with 7 distinct days", () => {
    const spring = weekDays("2026-03-29", 1);
    expect(spring[0]).toBe("2026-03-23");
    expect(spring[6]).toBe("2026-03-29");
    const fall = weekDays("2026-10-25", 0);
    expect(fall).toEqual([
      "2026-10-25",
      "2026-10-26",
      "2026-10-27",
      "2026-10-28",
      "2026-10-29",
      "2026-10-30",
      "2026-10-31",
    ]);
  });
});

describe("monthGrid", () => {
  test("covers the month with whole weeks", () => {
    const weeks = monthGrid("2026-12-17", 1);
    expect(weeks.length).toBe(5);
    expect(weeks[0][0]).toBe("2026-11-30");
    expect(weeks[4][6]).toBe("2027-01-03");
  });
  test("has 4 rows for a February that fits", () => {
    // February 2027 starts on a Monday and has 28 days.
    const weeks = monthGrid("2027-02-10", 1);
    expect(weeks.length).toBe(4);
    expect(weeks[0][0]).toBe("2027-02-01");
    expect(weeks[3][6]).toBe("2027-02-28");
  });
  test("has 6 rows when the month needs them", () => {
    // August 2026 starts on a Saturday and has 31 days.
    const weeks = monthGrid("2026-08-01", 1);
    expect(weeks.length).toBe(6);
    expect(weeks[5][6]).toBe("2026-09-06");
  });
  test("follows the week start", () => {
    expect(monthGrid("2026-11-01", 0)[0][0]).toBe("2026-11-01");
    expect(monthGrid("2026-11-01", 1)[0][0]).toBe("2026-10-26");
  });
});

describe("periods", () => {
  test("shift by a day, a week or a month", () => {
    expect(shiftAnchor("day", "2026-12-31", 1)).toBe("2027-01-01");
    expect(shiftAnchor("week", "2026-12-06", -1)).toBe("2026-11-29");
    expect(shiftAnchor("month", "2026-01-31", 1)).toBe("2026-02-01");
  });
  test("list the days a view shows", () => {
    expect(viewDays("day", "2026-12-06", 1)).toEqual(["2026-12-06"]);
    expect(viewDays("week", "2026-12-06", 1)).toHaveLength(7);
    expect(viewDays("month", "2026-12-06", 1)).toHaveLength(35);
  });
  test("titles name the days on screen", () => {
    // Nov 30 to Dec 6: not "November 2026".
    expect(periodTitle("week", "2026-12-05", 1)).toBe("Nov – Dec 2026");
    expect(periodTitle("week", "2026-12-10", 1)).toBe("December 2026");
    expect(periodTitle("week", "2026-12-31", 1)).toBe("Dec 2026 – Jan 2027");
    expect(periodTitle("month", "2026-12-31", 1)).toBe("December 2026");
    expect(periodTitle("day", "2026-12-06", 1)).toBe("Sunday 6 December 2026");
  });
});

describe("time on a day", () => {
  test("round-trips wall-clock minutes", () => {
    const ms = atMinutes("2026-12-06", 9 * 60 + 30);
    expect(new Date(ms).getHours()).toBe(9);
    expect(minutesOn(ms, "2026-12-06")).toBe(570);
  });
  test("clamps to the day", () => {
    expect(minutesOn(atMinutes("2026-12-05", 1380), "2026-12-06")).toBe(0);
    expect(minutesOn(atMinutes("2026-12-07", 60), "2026-12-06")).toBe(1440);
    expect(atMinutes("2026-12-06", 1440)).toBe(atMinutes("2026-12-07", 0));
  });
  test("keeps wall-clock positions on DST days", () => {
    // Spring forward: 02:00 to 03:00 does not exist, the day is 23 hours.
    const spring = atMinutes("2026-03-30", 0) - atMinutes("2026-03-29", 0);
    expect(spring).toBe(23 * 3_600_000);
    expect(minutesOn(atMinutes("2026-03-29", 600), "2026-03-29")).toBe(600);
    // Fall back: the day is 25 hours, 10:00 still sits at the 10:00 line.
    const fall = atMinutes("2026-10-26", 0) - atMinutes("2026-10-25", 0);
    expect(fall).toBe(25 * 3_600_000);
    expect(minutesOn(atMinutes("2026-10-25", 600), "2026-10-25")).toBe(600);
  });
  test("snaps and formats", () => {
    expect(snap(7)).toBe(0);
    expect(snap(8)).toBe(15);
    expect(snap(52, 30)).toBe(60);
    expect(formatMinutes(570)).toBe("09:30");
    expect(formatMinutes(1440)).toBe("00:00");
    expect(parseMinutes("9:05")).toBe(545);
    expect(parseMinutes("24:00")).toBeNull();
    expect(parseMinutes("noon")).toBeNull();
  });
  test("lists the days an interval touches", () => {
    const a = atMinutes("2026-12-06", 1380);
    expect(daysTouched(a, atMinutes("2026-12-07", 60))).toEqual([
      "2026-12-06",
      "2026-12-07",
    ]);
    expect(daysTouched(a, atMinutes("2026-12-07", 0))).toEqual(["2026-12-06"]);
  });
});

describe("layoutOverlaps", () => {
  test("gives lone and touching items the full width", () => {
    const out = layoutOverlaps([
      { id: "a", start: 0, end: 60 },
      { id: "b", start: 60, end: 120 },
    ]);
    expect(out.get("a")).toEqual({ id: "a", col: 0, cols: 1, depth: 0 });
    expect(out.get("b")).toEqual({ id: "b", col: 0, cols: 1, depth: 0 });
  });
  test("puts items starting together side by side", () => {
    const out = layoutOverlaps([
      { id: "a", start: 540, end: 600 },
      { id: "b", start: 555, end: 660 },
    ]);
    expect(out.get("a")).toMatchObject({ col: 0, cols: 2, depth: 0 });
    expect(out.get("b")).toMatchObject({ col: 1, cols: 2, depth: 0 });
  });
  test("cascades a later overlapping item instead of halving both", () => {
    const out = layoutOverlaps([
      { id: "a", start: 540, end: 660 },
      { id: "b", start: 600, end: 720 },
      { id: "c", start: 800, end: 860 },
    ]);
    expect(out.get("a")).toMatchObject({ col: 0, cols: 1, depth: 0 });
    expect(out.get("b")).toMatchObject({ col: 0, cols: 1, depth: 1 });
    expect(out.get("c")).toMatchObject({ col: 0, cols: 1, depth: 0 });
  });
  test("reuses a free column in a row and paints in start order", () => {
    const out = layoutOverlaps([
      { id: "c", start: 20, end: 60 },
      { id: "b", start: 0, end: 15 },
      { id: "a", start: 0, end: 120 },
    ]);
    expect(out.get("a")).toMatchObject({ col: 0, cols: 2 });
    expect(out.get("b")).toMatchObject({ col: 1, cols: 2 });
    expect(out.get("c")).toMatchObject({ col: 1, cols: 2, depth: 0 });
    expect([...out.keys()]).toEqual(["a", "b", "c"]);
  });
});

describe("calendar owners and habit blocks", () => {
  const task = (i: number): Task => ({
    id: String(i),
    title: i ? `Water ${i}` : "Water",
    rank: `a${i}`,
    status: "todo",
    priority: "none",
    reminders: [],
    tagIds: [],
    postponed: [],
    focus: [],
    createdAt: 0,
    updatedAt: i,
  });
  const daily: TrackedHabit = {
    id: "h",
    title: "Water",
    negative: false,
    quit: false,
    every: 0,
    startOn: "2024-03-01",
    weeklyGoal: 0,
    weekdays: 127,
    icon: "sprout",
    amountGoal: 1,
    amountStep: 1,
    slots: [{ rank: "a0" }],
    rating: false,
    segmented: false,
    days: { "2024-03-04": { amount: 1, goal: 1 } },
    createdAt: 0,
    updatedAt: 0,
    daysOff: [],
  };

  test("keeps exact matches ahead of recent task prefixes and omits archived habits", () => {
    const tasks = Array.from({ length: 8 }, (_, i) => task(i));
    const archived = { ...daily, id: "archived", endOn: "2024-03-02" };
    const matches = matchingOwners(tasks, [daily, archived], [], " water ");
    expect(matches.slice(0, 2).map((m) => m.owner)).toEqual([
      { taskId: "0" },
      { habitId: "h" },
    ]);
    expect(matches.some((item) => item.id === "archived")).toBe(false);
  });

  test("reads a habit's check-in on the block's local start day", () => {
    const start = new Date(2024, 2, 4, 23, 30).getTime();
    const entry: Entry = {
      id: "b",
      calendarId: "c",
      habitId: "h",
      startAt: start,
      endAt: start + 3_600_000,
      status: "confirmed",
      busy: true,
      reminders: [],
      tagIds: [],
      createdAt: 0,
      updatedAt: 0,
    };
    const o: Occurrence = {
      entryId: "b",
      start,
      end: start + 3_600_000,
      title: "",
    };
    const entries = new Map([["b", entry]]);
    const items = buildItems(
      [],
      entries,
      [o],
      [daily],
      new Map(),
      () => true,
      "2024-03-10",
    );
    expect(items[0]).toMatchObject({ done: true, title: "Water" });
    expect(
      buildItems([], entries, [o], [], new Map(), () => true),
    ).toHaveLength(0);
  });
});

test("the next free slot skips busy spans and stops at the end of the day", () => {
  const m = 60_000;
  const busy = [
    { start: 60 * m, end: 120 * m },
    { start: 130 * m, end: 180 * m },
  ];
  expect(nextFree(busy, 50 * m, 30, 600 * m)).toBe(180 * m);
  expect(nextFree(busy, 0, 45, 600 * m)).toBe(0);
  expect(nextFree(busy, 170 * m, 60, 200 * m)).toBeNull();
});
