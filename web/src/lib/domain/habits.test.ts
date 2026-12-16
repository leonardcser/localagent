import { expect, test } from "bun:test";
import type { DayOff } from "../api/types.ts";
import {
  atStake,
  dayLabel,
  dayOffOn,
  dayScore,
  habitHistory,
  letGo,
  maxHabitAmount,
  isDone,
  planned,
  progress,
  type Schedule,
  schedule,
  scheduleFields,
  scheduled,
  section,
  settled,
  share,
  streak,
  type TrackedHabit,
  tapped,
  tracked,
  weekCount,
  weekScore,
} from "./habits.ts";

const monday = "2024-03-04";
const sunday = "2024-03-10";
const next = "2024-03-11";
const daily: TrackedHabit = {
  id: "water",
  title: "Water",
  negative: false,
  quit: false,
  every: 0,
  startOn: monday,
  weekdays: 127,
  weeklyGoal: 0,
  icon: "droplet",
  slots: [{ rank: "a0" }],
  rating: false,
  segmented: false,
  amountGoal: 1,
  amountStep: 1,
  days: done(monday),
  daysOff: [],
  createdAt: 0,
  updatedAt: 0,
};
function done(...days: string[]) {
  return Object.fromEntries(days.map((day) => [day, { amount: 1, goal: 1 }]));
}
/** Days off from `startOn` until `endOn` (open-ended without), for every habit unless `habitId`. */
function off(startOn: string, endOn?: string, habitId?: string): DayOff {
  return { id: startOn, habitId, startOn, endOn, createdAt: 0, updatedAt: 0 };
}
const avoid = {
  ...daily,
  negative: true,
  days: { [sunday]: { amount: 0, goal: 1 } },
};
const weekly = {
  ...daily,
  weeklyGoal: 3,
  weekdays: 0,
  days: done(monday, "2024-03-08", sunday, next),
};

test("check-ins toggle binary habits and add the configured amount beyond a measured goal", () => {
  const tap = (h: TrackedHabit, day: string) =>
    tapped(h, progress(h, day)).amount;
  expect(tap(daily, monday)).toBe(0);
  expect(tap(avoid, sunday)).toBe(1);
  const h = {
    ...daily,
    amountGoal: 8,
    days: { [monday]: { amount: 7, goal: 8 } },
  };
  expect(tap(h, sunday)).toBe(1);
  h.amountStep = 3;
  expect(tap(h, monday)).toBe(10);
  h.days[monday].amount = 10;
  expect(tap(h, monday)).toBe(13);
  h.days[monday].amount = maxHabitAmount - 1;
  expect(tap(h, monday)).toBe(maxHabitAmount);
});

test("a habit done at two times of day is met once both are checked", () => {
  const skincare: TrackedHabit = {
    ...daily,
    amountGoal: 2,
    slots: [
      { label: "Morning", rank: "a0" },
      { label: "Evening", rank: "a9" },
    ],
    days: {},
  };
  const evening = tapped(skincare, progress(skincare, monday), 1);
  expect(evening).toMatchObject({ amount: 1, checked: 2 });
  expect(settled(skincare, evening)).toBe(false);
  const both = tapped(skincare, evening, 0);
  expect(both).toMatchObject({ amount: 2, checked: 3 });
  expect(tapped(skincare, both, 1)).toMatchObject({ amount: 1, checked: 1 });
  // The other time let go settles the day as a miss.
  expect(settled(skincare, letGo(evening, 0, true))).toBe(true);
});

test("letting today go ends the wait: a miss now, no longer at stake", () => {
  const h = { ...daily, days: done(monday, "2024-03-05") };
  const today = "2024-03-06";
  expect(streak(h, today)).toEqual({ count: 2, fragile: false });
  expect(atStake(h, today, today)).toBe(true);
  h.days[today] = letGo(progress(h, today), 0, true);
  expect(streak(h, today)).toEqual({ count: 2, fragile: true });
  expect(atStake(h, today, today)).toBe(false);
  // Doing it after all takes the miss back.
  expect(tapped(h, h.days[today])).toEqual({
    amount: 1,
    goal: 1,
    missed: 0,
  });
});

test("quantities contribute a single win only after meeting the recorded goal", () => {
  const h = {
    ...daily,
    amountGoal: 12,
    days: {
      [monday]: { amount: 9, goal: 8 },
      [next]: { amount: 11, goal: 12 },
    },
  };
  expect(isDone(h, monday, next)).toBe(true);
  expect(dayScore([h], next, next, 80).done).toBe(0);
  expect(weekCount({ ...h, weeklyGoal: 2, weekdays: 0 }, next, next)).toBe(0);
});

test("history agrees with daily scores and separates days off, partial progress and weekly wins", () => {
  const measured = {
    ...daily,
    amountGoal: 8,
    days: { [monday]: { amount: 4, goal: 8 } },
    daysOff: [off(sunday, next)],
  };
  const dates = [monday, sunday, next];
  const habits = [measured, avoid, weekly];
  const report = habitHistory(habits, dates, 50);
  expect(report.scores).toEqual(
    dates.map((day) => dayScore(habits, day, next, 50)),
  );
  expect(report.rows[0].days).toEqual([
    { amount: 4, goal: 8 },
    null,
    { amount: 0, goal: 8 },
  ]);
  expect(report.rows[0].due).toBe(2);
  expect(report.weekly).toBe(3);
  expect(report.wins).toBe(2);
});

test("a rating meets its day at the good-day bar and fills out of the scale", () => {
  const rated: TrackedHabit = {
    ...daily,
    rating: true,
    amountGoal: 3,
    days: {},
  };
  const low = { amount: 2, goal: 3 };
  expect(share(rated, low)).toBe(0.4);
  expect(dayLabel(rated, low)).toBe("2/5");
  expect(dayLabel(rated, { amount: 0, goal: 3 })).toBe("Not rated");
  rated.days[monday] = { amount: 3, goal: 3 };
  expect(isDone(rated, monday, monday)).toBe(true);
  expect(share(rated, rated.days[monday])).toBe(1);
});

test("negative habits start checked only on eligible dates", () => {
  expect(isDone(avoid, "2024-03-03", sunday)).toBe(false);
  expect(isDone(avoid, monday, sunday)).toBe(true);
  expect(isDone(avoid, sunday, sunday)).toBe(false);
  expect(isDone(avoid, next, sunday)).toBe(false);
  expect(isDone({ ...avoid, endOn: next }, next, next)).toBe(false);
  expect(streak(avoid, sunday)).toEqual({ count: 6, fragile: true });
  expect(streak({ ...avoid, weekdays: 31 }, next).count).toBe(6);
});

test("a slip ends the streak of a habit to quit but not one to cut back", () => {
  expect(streak(avoid, next)).toEqual({ count: 7, fragile: false });
  expect(streak({ ...avoid, quit: true }, next)).toEqual({
    count: 1,
    fragile: false,
  });
  expect(streak({ ...avoid, quit: true }, sunday)).toEqual({
    count: 0,
    fragile: false,
  });
});

test("only fixed days affect the daily target; a rest day earns no award", () => {
  expect(dayScore([weekly], monday, monday, 80).reached).toBe(false);
  const habits = [daily, daily, daily, daily, { ...daily, days: {} }, weekly];
  expect(dayScore(habits, monday, monday, 80)).toEqual({
    total: 5,
    done: 4,
    percent: 80,
    required: 4,
    reached: true,
    remaining: 0,
  });
  expect(dayScore(habits, monday, monday, 81).remaining).toBe(1);
});

test("weekly goals reset on Monday and incomplete current periods preserve streaks", () => {
  expect(weekCount(weekly, sunday, sunday)).toBe(3);
  expect(weekCount(weekly, next, next)).toBe(1);
  expect(
    weekCount(
      { ...weekly, negative: true, days: avoid.days },
      monday,
      "2024-03-07",
    ),
  ).toBe(4);
  expect(
    weekCount(
      {
        ...weekly,
        negative: true,
        days: { [monday]: { amount: 0, goal: 1 } },
      },
      monday,
      "2024-03-07",
    ),
  ).toBe(3);
  expect(streak(weekly, next).count).toBe(1);
  expect(streak(weekly, "2024-03-18")).toEqual({ count: 1, fragile: true });
  expect(streak(daily, "2024-03-05").count).toBe(1);
});

test("a streak survives one missed day and ends at two in a row", () => {
  const h = { ...daily, days: done(monday, "2024-03-05", "2024-03-07") };
  expect(streak(h, "2024-03-08")).toEqual({ count: 3, fragile: false });
  expect(streak(h, "2024-03-09")).toEqual({ count: 3, fragile: true });
  expect(streak(h, sunday)).toEqual({ count: 0, fragile: false });
});

test("weekly progress moves on each check-in without giving extra credit", () => {
  const once = { ...weekly, weeklyGoal: 1 };
  const twice = { ...weekly, weeklyGoal: 2, days: {} };
  expect(weekScore([once, twice], sunday, sunday)).toEqual({
    done: 1,
    total: 3,
    wins: 1,
    percent: 33,
  });
});

test("days off excuse positive and negative habits without breaking streaks", () => {
  const daysOff = [off("2024-03-05", next)];
  const build = { ...daily, daysOff, days: done(monday, next) };
  const negative = { ...avoid, daysOff };
  expect(dayScore([build, negative], sunday, next, 80).total).toBe(0);
  expect(isDone(negative, sunday, next)).toBe(false);
  expect(streak(negative, next).count).toBe(2);
  expect(streak(build, next).count).toBe(2);
  const resting = { ...negative, daysOff: [...daysOff, off(next)] };
  expect(dayScore([resting, build], next, next, 80).total).toBe(1);
  expect(streak(resting, next).count).toBe(1);
});

test("a day off for every habit covers all of them; one for a habit covers only it", () => {
  const read = { ...daily, id: "read" };
  const list = tracked(
    [daily, read],
    [off(monday, "2024-03-05"), off(sunday, undefined, "read")],
  );
  expect(list.map((h) => h.daysOff.length)).toEqual([1, 2]);
  expect(dayOffOn(list[1].daysOff, "2024-03-20")?.startOn).toBe(sunday);
  expect(dayOffOn(list[0].daysOff, "2024-03-05")).toBeUndefined();
});

test("an interrupted week neither earns a free win nor breaks a weekly streak", () => {
  const h = { ...weekly, daysOff: [off(next, "2024-03-17")] };
  expect(weekCount(h, next, "2024-03-18")).toBe(0);
  expect(streak(h, "2024-03-18").count).toBe(1);

  const avoidWeekly = { ...weekly, negative: true, days: {} };
  const away = (endOn: string) => ({
    ...avoidWeekly,
    daysOff: [off(next, endOn)],
  });
  expect(streak(away("2024-03-18"), "2024-03-18").count).toBe(1);
  expect(streak(away("2024-03-15"), "2024-03-18").count).toBe(2);
});

test("a habit every few days is due again until it is done", () => {
  const plants = {
    ...daily,
    every: 2,
    startOn: "2024-03-01",
    days: done("2024-03-01", "2024-03-04"),
  };
  const due = [
    "2024-03-01",
    "2024-03-02",
    "2024-03-03",
    "2024-03-04",
    "2024-03-05",
    "2024-03-06",
    "2024-03-07",
  ].filter((d) => scheduled(plants, d));
  expect(due).toEqual([
    "2024-03-01",
    "2024-03-03",
    "2024-03-04",
    "2024-03-06",
    "2024-03-07",
  ]);
  expect(streak(plants, "2024-03-07")).toEqual({ count: 2, fragile: true });
});

test("a weekly goal joins the daily list on its planned days", () => {
  const gym = { ...weekly, weekdays: 0b10101 };
  expect(planned(gym, monday)).toBe(true);
  expect(section(gym, monday)).toBe("daily");
  expect(section(gym, "2024-03-05")).toBe("weekly");
  expect(section(weekly, monday)).toBe("weekly");
});

test("each schedule is stored and read back as itself", () => {
  const schedules: Schedule[] = [
    { repeat: "daily" },
    { repeat: "days", days: 0b11111 },
    { repeat: "weekly", goal: 3, days: 0b10101 },
    { repeat: "weekly", goal: 2, days: 0 },
    { repeat: "every", every: 3 },
  ];
  for (const s of schedules) expect(schedule(scheduleFields(s))).toEqual(s);
});
