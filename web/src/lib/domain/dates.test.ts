import { describe, expect, test } from "bun:test";
import {
  addDays,
  countedDay,
  DEFAULT_DAY_END,
  setDayEnd,
  roughDuration,
  dateShortcuts,
  addMonths,
  dayHeading,
  daysBetween,
  dueLabel,
  dueState,
  localDay,
  withDay,
} from "./dates.ts";

describe("localDay", () => {
  test("uses local time, not UTC", () => {
    // 00:30 local on Dec 6 is still Dec 5 in UTC for zones east of UTC.
    expect(localDay(new Date(2026, 11, 6, 0, 30))).toBe("2026-12-06");
    expect(localDay(new Date(2026, 11, 5, 23, 59))).toBe("2026-12-05");
  });
});

describe("addDays / addMonths", () => {
  test("crosses month and year ends", () => {
    expect(addDays("2026-12-31", 1)).toBe("2027-01-01");
    expect(addDays("2026-03-01", -1)).toBe("2026-02-28");
  });
  test("is safe across DST changes", () => {
    expect(addDays("2026-03-28", 1)).toBe("2026-03-29");
    expect(addDays("2026-03-29", 1)).toBe("2026-03-30");
    expect(addDays("2026-10-25", 1)).toBe("2026-10-26");
  });
  test("clamps to the end of shorter months", () => {
    expect(addMonths("2026-01-31", 1)).toBe("2026-02-28");
    expect(addMonths("2026-11-15", 2)).toBe("2027-01-15");
  });
});

describe("daysBetween", () => {
  test("counts calendar days", () => {
    expect(daysBetween("2026-12-06", "2026-12-06")).toBe(0);
    expect(daysBetween("2026-12-06", "2026-12-13")).toBe(7);
    expect(daysBetween("2026-12-06", "2026-11-30")).toBe(-6);
    expect(daysBetween("2026-03-28", "2026-03-30")).toBe(2);
  });
});

describe("dueState", () => {
  const today = "2026-12-06";
  test("compares the date part only", () => {
    expect(dueState("2026-12-05", today)).toBe("overdue");
    expect(dueState("2026-12-06T08:00", today)).toBe("today");
    expect(dueState("2026-12-07", today)).toBe("future");
  });
});

describe("dueLabel", () => {
  const today = "2026-12-06"; // a Sunday
  test("relative words near today", () => {
    expect(dueLabel("2026-12-06", today)).toBe("Today");
    expect(dueLabel("2026-12-07", today)).toBe("Tomorrow");
    expect(dueLabel("2026-12-05", today)).toBe("Yesterday");
  });
  test("weekday within the coming week, days ago within the past week", () => {
    expect(dueLabel("2026-12-10", today)).toBe("Thu");
    expect(dueLabel("2026-12-02", today)).toBe("4d ago");
  });
  test("month and day further out, year when not current", () => {
    expect(dueLabel("2026-12-25", today)).toBe("Dec 25");
    expect(dueLabel("2027-01-20", today)).toBe("Jan 20, 2027");
  });
  test("appends the time", () => {
    expect(dueLabel("2026-12-06T09:30", today)).toBe("Today 09:30");
  });
});

describe("dayHeading", () => {
  const today = "2026-12-06";
  test("names nearby days, spells out others", () => {
    expect(dayHeading("2026-12-06", today)).toBe("Today");
    expect(dayHeading("2026-12-05", today)).toBe("Yesterday");
    expect(dayHeading("2026-12-04", today)).toBe("Friday 4 December");
    expect(dayHeading("2025-12-04", today)).toBe("Thursday 4 December 2025");
  });
});

describe("dateShortcuts / withDay", () => {
  test("weekend and next week from a Sunday and a Friday", () => {
    // 2026-12-06 is a Sunday.
    expect(dateShortcuts("2026-12-06").map((o) => o.day)).toEqual([
      "2026-12-06",
      "2026-12-07",
      "2026-12-12",
    ]);
    expect(
      dateShortcuts("2026-12-11").map((o) => `${o.label}:${o.day}`),
    ).toEqual([
      "Today:2026-12-11",
      "Tomorrow:2026-12-12",
      "Next week:2026-12-14",
    ]);
  });

  test("keeps a due time", () => {
    expect(withDay("2026-12-06T09:30", "2026-12-08")).toBe("2026-12-08T09:30");
    expect(withDay(undefined, "2026-12-08")).toBe("2026-12-08");
  });
});

test("roughDuration shows minutes under an hour, else whole hours", () => {
  const min = 60_000;
  expect(roughDuration(32 * min)).toBe("32m");
  expect(roughDuration(59 * min)).toBe("59m");
  expect(roughDuration(60 * min)).toBe("1h");
  expect(roughDuration(185 * min)).toBe("3h");
  expect(roughDuration(210 * min)).toBe("4h");
});

describe("countedDay", () => {
  test("a late night counts for the day before until the day ends", () => {
    setDayEnd(4 * 60);
    expect(countedDay(new Date(2024, 2, 10, 1, 30))).toBe("2024-03-09");
    expect(countedDay(new Date(2024, 2, 10, 3, 59))).toBe("2024-03-09");
    expect(countedDay(new Date(2024, 2, 10, 4, 0))).toBe("2024-03-10");
    expect(countedDay(new Date(2024, 2, 9, 23, 30))).toBe("2024-03-09");
    setDayEnd(0);
    expect(countedDay(new Date(2024, 2, 10, 0, 0))).toBe("2024-03-10");
    setDayEnd(DEFAULT_DAY_END);
  });
});
