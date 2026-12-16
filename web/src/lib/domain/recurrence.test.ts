import { describe, expect, test } from "bun:test";
import {
  describeRecurrence,
  formatRule,
  parseRule,
  shortRecurrence,
} from "./recurrence.ts";
import {
  describeReminders,
  reminderOptions,
  toggleReminder,
} from "./reminders.ts";

describe("recurrence", () => {
  test("describes presets and custom rules", () => {
    expect(describeRecurrence("FREQ=MONTHLY")).toBe("Every month");
    expect(describeRecurrence("FREQ=WEEKLY;INTERVAL=2")).toBe("Every 2 weeks");
    expect(describeRecurrence("FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR")).toBe(
      "Every weekday",
    );
    expect(describeRecurrence("FREQ=WEEKLY;BYDAY=MO,TH")).toBe(
      "Every week on Mon, Thu",
    );
    expect(describeRecurrence("garbage")).toBe("garbage");
    expect(shortRecurrence("FREQ=MONTHLY")).toBe("Monthly");
    expect(shortRecurrence("FREQ=DAILY;INTERVAL=3")).toBe("Every 3 days");
  });

  test("round-trips rules with weekdays in week order", () => {
    const rule = parseRule("FREQ=WEEKLY;INTERVAL=2;BYDAY=TH,MO");
    expect(rule).toEqual({ freq: "WEEKLY", interval: 2, byDay: ["TH", "MO"] });
    expect(rule && formatRule(rule)).toBe("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,TH");
    expect(formatRule({ freq: "MONTHLY", interval: 1, byDay: ["MO"] })).toBe(
      "FREQ=MONTHLY",
    );
  });
});

describe("reminders", () => {
  test("day-only tasks get whole-day offsets, timed ones also minutes", () => {
    expect(reminderOptions("2026-12-06").map((o) => o.minutes)).toEqual([
      0, 1440, 2880, 10080,
    ]);
    expect(reminderOptions("2026-12-06T09:00").map((o) => o.minutes)).toEqual([
      0, 15, 30, 60, 120, 1440, 2880, 10080,
    ]);
  });

  test("describes soonest first and toggles", () => {
    expect(describeReminders([1440, 0])).toBe("On the day, 1d before");
    expect(describeReminders([0, 45], "2026-12-06T09:00")).toBe(
      "On time, 45m before",
    );
    expect(describeReminders([])).toBe("");
    expect(toggleReminder([0], 1440)).toEqual([0, 1440]);
    expect(toggleReminder([0, 1440], 0)).toEqual([1440]);
  });
});
