import { afterAll, beforeAll, describe, expect, test } from "bun:test";
import {
  atMinutes,
  daysTouched,
  formatMinutes,
  layoutOverlaps,
  minutesOn,
  monthGrid,
  parseMinutes,
  periodTitle,
  shiftAnchor,
  snap,
  startOfWeek,
  viewDays,
  weekDays,
} from "./calendar.ts";

// DST cases need a zone with DST; Leo's is Europe/Zurich.
let zone: string | undefined;
beforeAll(() => {
  zone = process.env.TZ;
  process.env.TZ = "Europe/Zurich";
});
afterAll(() => {
  process.env.TZ = zone;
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
