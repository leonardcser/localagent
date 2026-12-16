import { describe, expect, test } from "bun:test";
import { linkTitle, parseQuickAdd } from "./quickAdd.ts";

// Sunday 6 December 2026.
const today = "2026-12-06";
const p = (s: string, tags: string[] = []) => parseQuickAdd(s, today, tags);

describe("parseQuickAdd", () => {
  test("plain title", () => {
    expect(p("Buy milk")).toEqual({
      title: "Buy milk",
      tags: [],
      priority: "none",
    });
  });

  test("trailing metadata in any order", () => {
    const q = p("Pay rent fri #finance !");
    expect(q.title).toBe("Pay rent");
    expect(q.due).toBe("2026-12-11");
    expect(q.tags).toEqual(["finance"]);
    expect(q.priority).toBe("high");
  });

  test("priority tokens", () => {
    expect(p("x !H").priority).toBe("high");
    expect(p("x !1").priority).toBe("high");
    expect(p("x !med").priority).toBe("medium");
    expect(p("x !2").priority).toBe("medium");
    expect(p("x !low").priority).toBe("low");
    expect(p("x !3").priority).toBe("low");
    expect(p("Wow !wow").title).toBe("Wow !wow");
  });

  test("by or due before a date sets the deadline, not the planned day", () => {
    const q = p("Essay tomorrow by friday");
    expect(q.title).toBe("Essay");
    expect(q.due).toBe("2026-12-07");
    expect(q.deadline).toBe("2026-12-11");
    expect(p("Tax return Due 25.12").deadline).toBe("2026-12-25");
    expect(p("Report by in 2 weeks").deadline).toBe("2026-12-20");
    expect(p("Report by in 2 weeks").due).toBeUndefined();
  });

  test("by or due without a date stays in the title", () => {
    expect(p("Stand by me")).toEqual({
      title: "Stand by me",
      tags: [],
      priority: "none",
    });
    expect(p("Pay what is due").title).toBe("Pay what is due");
    expect(p("by friday").title).toBe("by friday");
  });

  test("date words inside the title stay", () => {
    expect(p("Read Monday notes").title).toBe("Read Monday notes");
    expect(p("Read Monday notes").due).toBeUndefined();
  });

  test("relative days", () => {
    expect(p("x today").due).toBe(today);
    expect(p("x tomorrow").due).toBe("2026-12-07");
    expect(p("x tmr").due).toBe("2026-12-07");
    expect(p("x in 3 days").due).toBe("2026-12-09");
    expect(p("x in 2 weeks").due).toBe("2026-12-20");
    expect(p("x in 1 month").due).toBe("2027-01-06");
  });

  test("weekdays are the next occurrence, never today", () => {
    expect(p("x sun").due).toBe("2026-12-13");
    expect(p("x monday").due).toBe("2026-12-07");
    expect(p("x next mon").due).toBe("2026-12-14");
    expect(p("x next week").due).toBe("2026-12-07");
    expect(p("x next month").due).toBe("2027-01-01");
  });

  test("absolute dates roll over to next year once passed", () => {
    expect(p("x 25.12").due).toBe("2026-12-25");
    expect(p("x 1.3").due).toBe("2027-03-01");
    expect(p("x 1.3.2028").due).toBe("2028-03-01");
    expect(p("x dec 24").due).toBe("2026-12-24");
    expect(p("x 3 jan").due).toBe("2027-01-03");
    expect(p("x 2027-02-01").due).toBe("2027-02-01");
    expect(p("x 31.2").due).toBeUndefined();
  });

  test("recurrence", () => {
    expect(p("Pay rent monthly").rrule).toBe("FREQ=MONTHLY");
    expect(p("Pay rent monthly").due).toBe(today);
    expect(p("Water plants every 2 weeks").rrule).toBe(
      "FREQ=WEEKLY;INTERVAL=2",
    );
    const q = p("Gym every friday");
    expect(q.title).toBe("Gym");
    expect(q.rrule).toBe("FREQ=WEEKLY;BYDAY=FR");
    expect(q.due).toBe("2026-12-11");
    expect(p("Bills every month 25.12").due).toBe("2026-12-25");
  });

  test("tags reuse known spelling and accept slashes for areas", () => {
    expect(p("x #Finance", ["finance"]).tags).toEqual(["finance"]);
    expect(p("x #heig/s7 #work").tags).toEqual(["heig::s7", "work"]);
  });

  test("a lone metadata word is a title", () => {
    expect(p("today").title).toBe("today");
    expect(p("#idea").title).toBe("#idea");
  });

  test("links become the task url", () => {
    const q = p("Read https://example.com/post #read-later");
    expect(q.url).toBe("https://example.com/post");
    expect(q.title).toBe("Read");
    expect(q.tags).toEqual(["read-later"]);
    expect(p("https://www.example.com/a/b/").title).toBe("example.com/a/b");
  });
});

describe("linkTitle", () => {
  test("drops scheme and www", () => {
    expect(linkTitle("https://www.svelte.dev/")).toBe("svelte.dev");
    expect(linkTitle("not a url")).toBe("not a url");
  });
});
