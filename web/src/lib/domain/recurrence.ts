// Task recurrence is a small RRULE subset ("FREQ=MONTHLY;INTERVAL=2;BYDAY=MO").
// The server computes the next occurrence; the UI only offers and describes it.

export type Freq = "DAILY" | "WEEKLY" | "MONTHLY" | "YEARLY";

export interface Rule {
  freq: Freq;
  interval: number;
  byDay: string[];
}

export const RRULE_DAYS = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
const DAY_NAMES = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const WEEKDAYS = "MO,TU,WE,TH,FR";

export const recurrencePresets: { value: string; label: string }[] = [
  { value: "FREQ=DAILY", label: "Every day" },
  { value: `FREQ=WEEKLY;BYDAY=${WEEKDAYS}`, label: "Every weekday" },
  { value: "FREQ=WEEKLY", label: "Every week" },
  { value: "FREQ=WEEKLY;INTERVAL=2", label: "Every 2 weeks" },
  { value: "FREQ=MONTHLY", label: "Every month" },
  { value: "FREQ=YEARLY", label: "Every year" },
];

export function parseRule(rrule: string): Rule | null {
  const parts = Object.fromEntries(
    rrule
      .split(";")
      .map((p) => p.split("="))
      .filter((kv) => kv.length === 2),
  );
  const freq = parts.FREQ as Freq;
  if (!["DAILY", "WEEKLY", "MONTHLY", "YEARLY"].includes(freq)) return null;
  return {
    freq,
    interval: Math.max(1, Number.parseInt(parts.INTERVAL ?? "1", 10) || 1),
    byDay: parts.BYDAY ? parts.BYDAY.split(",") : [],
  };
}

export function formatRule(rule: Rule): string {
  const parts = [`FREQ=${rule.freq}`];
  if (rule.interval > 1) parts.push(`INTERVAL=${rule.interval}`);
  if (rule.freq === "WEEKLY" && rule.byDay.length)
    parts.push(
      `BYDAY=${RRULE_DAYS.filter((d) => rule.byDay.includes(d)).join(",")}`,
    );
  return parts.join(";");
}

const UNIT: Record<Freq, string> = {
  DAILY: "day",
  WEEKLY: "week",
  MONTHLY: "month",
  YEARLY: "year",
};

/** "Every month", "Every 2 weeks on Mon, Thu", "Every weekday". */
export function describeRecurrence(rrule: string): string {
  const rule = parseRule(rrule);
  if (!rule) return rrule;
  if (
    rule.freq === "WEEKLY" &&
    rule.interval === 1 &&
    rule.byDay.join(",") === WEEKDAYS
  )
    return "Every weekday";
  const unit = UNIT[rule.freq];
  let text =
    rule.interval > 1 ? `Every ${rule.interval} ${unit}s` : `Every ${unit}`;
  if (rule.freq === "WEEKLY" && rule.byDay.length)
    text += ` on ${rule.byDay.map((d) => DAY_NAMES[RRULE_DAYS.indexOf(d)] ?? d).join(", ")}`;
  return text;
}

/** Short form for row meta: "Monthly", "Weekly", "Every 2 weeks". */
export function shortRecurrence(rrule: string): string {
  const rule = parseRule(rrule);
  if (!rule) return "Repeats";
  if (rule.interval > 1) return `Every ${rule.interval} ${UNIT[rule.freq]}s`;
  return {
    DAILY: "Daily",
    WEEKLY: "Weekly",
    MONTHLY: "Monthly",
    YEARLY: "Yearly",
  }[rule.freq];
}
