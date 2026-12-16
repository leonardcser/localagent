import CalendarClock from "@lucide/svelte/icons/calendar-clock";
import CircleCheckBig from "@lucide/svelte/icons/circle-check-big";
import Target from "@lucide/svelte/icons/target";
import type { Metric } from "#lib/domain/statistics.ts";
import type { IconComponent } from "#lib/ui/types.ts";

export type MetricInfo = {
  key: Metric;
  title: string;
  icon: IconComponent;
  /** Text color class; marks use `currentColor`. */
  tint: string;
  empty: string;
};

/** The three daily series, in tab order, with their color and wording. */
export const metrics: readonly MetricInfo[] = [
  {
    key: "tasks",
    title: "Tasks done",
    icon: CircleCheckBig,
    tint: "text-accent",
    empty: "No tasks completed in this period.",
  },
  {
    key: "habits",
    title: "Daily habits",
    icon: Target,
    tint: "text-habit",
    empty: "No daily habits scheduled in this period.",
  },
  {
    key: "time",
    title: "Scheduled",
    icon: CalendarClock,
    tint: "text-block",
    empty: "No events or blocks scheduled in this period.",
  },
];

export function metricInfo(key: Metric): MetricInfo {
  return metrics.find((m) => m.key === key) ?? metrics[0];
}
