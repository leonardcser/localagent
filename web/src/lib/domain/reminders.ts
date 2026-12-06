// Reminder offsets understood by the gateway (pkg/todo ReminderOffsets).
// Date-only tasks (all of them in practice) only use the day-level ones.

export interface ReminderOption {
  key: string;
  label: string;
  short: string;
}

const dayLevel: ReminderOption[] = [
  { key: "0", label: "On the day", short: "On the day" },
  { key: "1d", label: "1 day before", short: "1d before" },
  { key: "2d", label: "2 days before", short: "2d before" },
  { key: "1w", label: "1 week before", short: "1w before" },
];

const timed: ReminderOption[] = [
  { key: "15m", label: "15 minutes before", short: "15m before" },
  { key: "30m", label: "30 minutes before", short: "30m before" },
  { key: "1h", label: "1 hour before", short: "1h before" },
  { key: "2h", label: "2 hours before", short: "2h before" },
];

/** Offsets that make sense for `due` (time-based ones need a due time). */
export function reminderOptions(due?: string): ReminderOption[] {
  if (due?.includes("T")) return [dayLevel[0], ...timed, ...dayLevel.slice(1)];
  return dayLevel;
}

const order = [...dayLevel, ...timed].map((o) => o.key);

/** "On the day", "On the day, 1d before". Unknown keys are kept as typed. */
export function describeReminders(keys: string[] | undefined): string {
  if (!keys?.length) return "";
  const all = [...dayLevel, ...timed];
  return [...keys]
    .sort((a, b) => order.indexOf(a) - order.indexOf(b))
    .map((k) => all.find((o) => o.key === k)?.short ?? k)
    .join(", ");
}

export function toggleReminder(
  keys: string[] | undefined,
  key: string,
): string[] {
  const list = keys ?? [];
  return list.includes(key) ? list.filter((k) => k !== key) : [...list, key];
}
