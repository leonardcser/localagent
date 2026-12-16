// Task reminders are minutes before the planned moment. A day-only task
// counts from the morning of its day (see src/planning/tasks.rs), so it only
// takes whole-day offsets.

export interface ReminderOption {
  minutes: number;
  label: string;
  short: string;
}

const dayLevel: ReminderOption[] = [
  { minutes: 0, label: "On the day", short: "On the day" },
  { minutes: 1440, label: "1 day before", short: "1d before" },
  { minutes: 2880, label: "2 days before", short: "2d before" },
  { minutes: 10080, label: "1 week before", short: "1w before" },
];

const timed: ReminderOption[] = [
  { minutes: 0, label: "At time of task", short: "On time" },
  { minutes: 15, label: "15 minutes before", short: "15m before" },
  { minutes: 30, label: "30 minutes before", short: "30m before" },
  { minutes: 60, label: "1 hour before", short: "1h before" },
  { minutes: 120, label: "2 hours before", short: "2h before" },
  ...dayLevel.slice(1),
];

/** Offsets that make sense for a local due value (time-based ones need a time). */
export function reminderOptions(due?: string): ReminderOption[] {
  return due?.includes("T") ? timed : dayLevel;
}

function short(minutes: number, due?: string): string {
  const known = reminderOptions(due).find((o) => o.minutes === minutes);
  if (known) return known.short;
  if (minutes % 1440 === 0) return `${minutes / 1440}d before`;
  if (minutes % 60 === 0) return `${minutes / 60}h before`;
  return `${minutes}m before`;
}

/** "On the day, 1d before", soonest first. */
export function describeReminders(minutes: number[], due?: string): string {
  return minutes
    .toSorted((a, b) => a - b)
    .map((m) => short(m, due))
    .join(", ");
}

export function toggleReminder(list: number[], minutes: number): number[] {
  return list.includes(minutes)
    ? list.filter((m) => m !== minutes)
    : [...list, minutes].sort((a, b) => a - b);
}
