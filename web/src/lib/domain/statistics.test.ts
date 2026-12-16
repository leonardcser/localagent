import { afterAll, beforeAll, expect, test } from "bun:test";
import type { Entry, Occurrence, Task } from "../api/types.ts";
import {
  addDays,
  DEFAULT_DAY_END,
  duration,
  parseDay,
  setDayEnd,
} from "./dates.ts";
import type { TrackedHabit } from "./habits.ts";
import {
  habitRate,
  keptRate,
  type Scheduled,
  scheduledTime,
  statistics,
  weekdayRates,
} from "./statistics.ts";
import { fromLocal } from "./taskDates.ts";

// Days end at midnight here, so a moment's day is its date.
beforeAll(() => setDayEnd(0));
afterAll(() => setDayEnd(DEFAULT_DAY_END));

const first = "2024-03-09";
const last = addDays(first, 6);
const today = addDays(first, 30);
const midnight = (offset: number) => parseDay(addDays(first, offset)).getTime();
const hour = 3600000;
const task: Task = {
  id: "t",
  title: "Walk",
  rank: "a",
  priority: "none",
  status: "done",
  dueOn: first,
  reminders: [],
  tagIds: [],
  postponed: [],
  focus: [],
  createdAt: midnight(-1),
  updatedAt: midnight(1),
  closedAt: midnight(1),
};
const block: Scheduled = {
  kind: "task",
  start: midnight(0) - hour,
  end: midnight(0) + hour,
};
const habit: TrackedHabit = {
  id: "h",
  title: "Water",
  startOn: first,
  weekdays: 127,
  negative: false,
  quit: false,
  every: 0,
  weeklyGoal: 0,
  icon: "droplet",
  slots: [{ rank: "a" }],
  rating: false,
  segmented: false,
  amountGoal: 1,
  amountStep: 1,
  days: { [first]: { amount: 1, goal: 1 } },
  daysOff: [],
  createdAt: 0,
  updatedAt: 0,
};

test("standalone events count toward scheduled time separately from tasks", () => {
  const event: Scheduled = {
    kind: "event",
    start: midnight(1),
    end: midnight(1) + 2 * hour,
  };
  const s = statistics([], [], [block, event], 80, 2, last, 7, today);
  expect(s.total.scheduled).toBe(3 * hour);
  expect(s.taskTime).toBe(hour);
  expect(s.eventTime).toBe(2 * hour);
});

test("weekday rates pool opportunities and leave unscheduled weekdays empty", () => {
  const { bars } = statistics([], [], [], 80, 2, last, 30, today);
  bars[0].due = 2;
  bars[0].done = 2;
  bars[7].due = 2;
  const rates = weekdayRates(bars);
  const weekday = (parseDay(bars[0].day).getDay() + 6) % 7;
  expect(rates[weekday]).toEqual({ done: 2, due: 4, rate: 50 });
  expect(rates[(weekday + 1) % 7].rate).toBeNull();
});

test("task creation and completion fall into independent local days", () => {
  const data = statistics(
    [
      task,
      { ...task, id: "b", closedAt: midnight(0), createdAt: midnight(0) },
      { ...task, id: "c", closedAt: midnight(7) },
    ],
    [],
    [],
    80,
    2,
    last,
    7,
    today,
  );
  expect(data.created).toBe(1);
  expect(data.total.completed).toBe(2);
  expect(data.bars.map((b) => b.completed)).toEqual([1, 1, 0, 0, 0, 0, 0]);
});

test("commitments count against the planned day and won days need the habit target and enough focus tasks", () => {
  const day = (offset: number) => addDays(first, offset);
  const tasks: Task[] = [
    { ...task, id: "a", closedAt: midnight(0), deadlineOn: day(0) },
    { ...task, id: "b", dueOn: day(1), closedAt: midnight(2) },
    {
      ...task,
      id: "c",
      status: "todo",
      dueOn: day(2),
      closedAt: undefined,
      postponed: [day(1)],
    },
    {
      ...task,
      id: "d",
      dueOn: undefined,
      dueAt: fromLocal(`${day(3)}T09:00`),
      closedAt: midnight(3) + hour,
      deadlineOn: day(2),
    },
    // A focus task left open loses its day, unlike a postponed plain task.
    {
      ...task,
      id: "f",
      status: "todo",
      dueOn: undefined,
      closedAt: undefined,
      focus: [day(3)],
    },
    // Cancelled: its postponement still counts, the task itself doesn't.
    {
      ...task,
      id: "e",
      status: "cancelled",
      dueOn: day(0),
      closedAt: midnight(4),
      postponed: [day(1)],
    },
  ];
  const habits = [
    {
      ...habit,
      days: {
        [day(0)]: habit.days[first],
        [day(3)]: habit.days[first],
      },
    },
  ];
  const data = statistics(tasks, habits, [], 80, 2, last, 7, day(2));
  expect(data.bars.map((b) => b.kept)).toEqual([1, 0, 0, 1, 0, 0, 0]);
  expect(data.bars.map((b) => b.broken)).toEqual([0, 3, 0, 0, 0, 0, 0]);
  expect(keptRate(data.total)).toBe(40);
  expect(data.postponed).toBe(2);
  expect(data.total.completed).toBe(3);
  expect([data.deadlinesMet, data.deadlines]).toEqual([1, 2]);
  expect(data.won).toEqual([true, false, false, false, false, false, false]);
  expect(data.daysWon).toBe(1);
  expect([data.bars[3].focus, data.bars[3].focusDone]).toEqual([1, 0]);
  const later = statistics(tasks, habits, [], 80, 2, last, 7, today);
  expect(later.bars[2].broken).toBe(1);
});

test("scheduled time counts timed occurrences that were not cancelled", () => {
  const entry = (id: string, more: Partial<Entry>): [string, Entry] => [
    id,
    {
      id,
      calendarId: "c",
      status: "confirmed",
      busy: true,
      reminders: [],
      tagIds: [],
      createdAt: 0,
      updatedAt: 0,
      ...more,
    },
  ];
  const entries = new Map([
    entry("block", { habitId: "h" }),
    entry("trip", { title: "Trip" }),
    entry("off", { title: "Off", status: "cancelled" }),
  ]);
  const at = (entryId: string, more: Partial<Occurrence> = {}) => ({
    entryId,
    start: midnight(0),
    end: midnight(0) + hour,
    title: "",
    ...more,
  });
  expect(
    scheduledTime(entries, [
      at("block"),
      at("trip", { startOn: first, endOn: addDays(first, 1) }),
      at("off"),
      at("gone"),
    ]),
  ).toEqual([{ kind: "habit", start: midnight(0), end: midnight(0) + hour }]);
});

test("spanning reservations are clipped, split across local midnights and counted once", () => {
  const data = statistics(
    [],
    [],
    [
      block,
      { kind: "habit", start: midnight(2) - hour, end: midnight(2) + hour },
      { ...block, start: midnight(7) - hour / 2, end: midnight(7) + hour },
    ],
    80,
    2,
    last,
    7,
    today,
  );
  expect(data.count).toBe(3);
  expect(data.taskTime).toBe(hour * 1.5);
  expect(data.habitTime).toBe(hour * 2);
  expect(duration(data.total.scheduled)).toBe("3h 30m");
  expect(data.bars.map((b) => b.scheduled / hour)).toEqual([
    1, 1, 1, 0, 0, 0, 0.5,
  ]);
});

test("daily consistency excludes days off, archived days and flexible weekly check-ins", () => {
  const daysOff = [
    { id: "off", startOn: addDays(first, 2), createdAt: 0, updatedAt: 0 },
  ];
  const data = statistics(
    [],
    [
      { ...habit, daysOff },
      { ...habit, negative: true, days: {}, endOn: addDays(first, 1) },
      { ...habit, weeklyGoal: 3, weekdays: 0, daysOff },
    ],
    [],
    80,
    2,
    last,
    7,
    today,
  );
  expect(data.tracked).toBe(2);
  expect(data.wins).toBe(1);
  expect(data.perfect).toBe(1);
  expect(data.weekly).toBe(1);
  expect(habitRate(data.total)).toBe(66);
  expect(habitRate(data.bars[1])).toBe(0);
  expect(habitRate(data.bars[2])).toBeNull();
});

test("heatmaps split reservations by local two-hour windows without dropping the last day", () => {
  const noon = new Date(2024, 2, 10, 12).getTime();
  const data = statistics(
    [task],
    [],
    [{ ...block, start: noon - hour, end: noon + hour / 2 }],
    80,
    2,
    addDays(first, 1),
    90,
    today,
  );
  expect(data.bars[89].completed).toBe(1);
  expect(data.hours[6][0].tasks).toBe(1);
  expect(data.hours[6][5].time).toBe(hour);
  expect(data.hours[6][6].time).toBe(hour / 2);
});
