import { duration } from "#lib/domain/dates.ts";
import type { Bucket, Metric } from "#lib/domain/statistics.ts";

/** Absolute differences keep small baselines from producing exaggerated
 * trends. Null when there is no meaningful baseline or no change. */
export function change(now: Bucket, before: Bucket, metric: Metric) {
  if (metric === "habits") {
    if (Math.min(now.due, before.due) < 7) return null;
    const points = Math.round(
      100 * (now.done / now.due - before.done / before.due),
    );
    if (!points) return null;
    return {
      up: points > 0,
      short: `${Math.abs(points)} pts`,
      long: `${Math.abs(points)} percentage ${Math.abs(points) === 1 ? "point" : "points"} ${points > 0 ? "higher" : "lower"}`,
    };
  }
  if (metric === "tasks") {
    const n = now.completed - before.completed;
    if (!n || !before.completed) return null;
    return {
      up: n > 0,
      short: String(Math.abs(n)),
      long: `${Math.abs(n)} ${n > 0 ? "more" : "fewer"} ${Math.abs(n) === 1 ? "task" : "tasks"}`,
    };
  }
  const ms = now.scheduled - before.scheduled;
  if (!before.scheduled || Math.abs(ms) < 60000) return null;
  return {
    up: ms > 0,
    short: duration(Math.abs(ms)),
    long: `${duration(Math.abs(ms))} ${ms > 0 ? "more" : "less"}`,
  };
}

export function formatValue(n: number | null, metric: Metric) {
  if (n === null) return "-";
  if (metric === "time") return duration(n);
  if (metric === "habits") return `${Math.round(n)}%`;
  return String(Math.round(n * 10) / 10);
}

/** Axis and bar labels stay narrow enough for a fixed gutter: "1h30m". */
export function tickLabel(n: number, metric: Metric) {
  return formatValue(n, metric).replace(" ", "");
}

/** Keep ticks on whole tasks, minutes or hours even when the peak is odd. */
export function scale(metric: Metric, peak: number) {
  const unit = metric === "time" ? 60_000 : 1;
  const steps =
    metric === "time"
      ? [1, 5, 10, 15, 30, 60, 120, 180, 240, 360]
      : [1, 2, 5, 10, 20, 50];
  const step =
    (steps.find((n) => n * unit * 4 >= peak) ?? Math.ceil(peak / (4 * unit))) *
    unit;
  const max =
    metric === "habits" ? 100 : step * Math.max(2, Math.ceil(peak / step));
  const count = metric === "habits" ? 4 : max / step;
  return {
    max,
    ticks: Array.from({ length: count + 1 }, (_, i) => (i * max) / count),
  };
}

export const x = (i: number, count: number) => (100 * (i + 0.5)) / count;

/** An SVG path in a 100 × 100 viewBox. Never bridge unscheduled days. */
export function linePath(values: (number | null)[], max: number) {
  let path = "";
  for (const [i, value] of values.entries()) {
    if (value === null) continue;
    const first = i === 0 || values[i - 1] === null;
    path += `${first ? "M" : "L"}${x(i, values.length)},${100 - (value * 100) / max}`;
  }
  return path;
}
