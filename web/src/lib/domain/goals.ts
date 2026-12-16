import type { Goal, Habit, Horizon, Session, Task } from "#lib/api/types.ts";
import { addDays, addMonths, daysBetween, parseDay } from "./dates.ts";

/** Longest first: meaning on top, action at the bottom. */
export const horizons: Horizon[] = [
  "year",
  "quarter",
  "month",
  "week",
  "custom",
];

export const horizonLabels: Record<Horizon, string> = {
  week: "Week",
  month: "Month",
  quarter: "Quarter",
  year: "Year",
  custom: "Custom",
};

/** The period of `horizon` holding `day`, its end exclusive. Weeks start
 * on Monday, like weekly habits. A custom goal has no set period. */
export function period(
  horizon: Exclude<Horizon, "custom">,
  day: string,
): { startOn: string; endOn: string } {
  const [y, m] = day.split("-").map(Number);
  const pad = (n: number) => String(n).padStart(2, "0");
  if (horizon === "week") {
    const startOn = addDays(day, -((parseDay(day).getDay() + 6) % 7));
    return { startOn, endOn: addDays(startOn, 7) };
  }
  const month =
    horizon === "month" ? m : horizon === "quarter" ? m - ((m - 1) % 3) : 1;
  const startOn = `${y}-${pad(month)}-01`;
  const months = horizon === "month" ? 1 : horizon === "quarter" ? 3 : 12;
  return { startOn, endOn: addMonths(startOn, months) };
}

/** The period `n` steps from the one starting on `startOn`. */
export function shiftPeriod(
  horizon: Exclude<Horizon, "custom">,
  startOn: string,
  n: number,
) {
  const day =
    horizon === "week"
      ? addDays(startOn, 7 * n)
      : addMonths(
          startOn,
          n * (horizon === "month" ? 1 : horizon === "quarter" ? 3 : 12),
        );
  return period(horizon, day);
}

const monthDay = (day: string) =>
  parseDay(day).toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
  });

/** A period as people say it: "Week of Dec 14", "December 2026", "Q4 2026". */
export function periodLabel(
  horizon: Horizon,
  startOn: string,
  endOn: string,
  today?: string,
): string {
  if (horizon === "custom") return `Until ${monthDay(addDays(endOn, -1))}`;
  if (today && horizon !== "year") {
    const current = period(horizon, today);
    const name =
      horizon === "week" ? "week" : horizon === "month" ? "month" : "quarter";
    if (current.startOn === startOn) return `This ${name}`;
    if (shiftPeriod(horizon, current.startOn, 1).startOn === startOn)
      return `Next ${name}`;
    if (shiftPeriod(horizon, current.startOn, -1).startOn === startOn)
      return `Last ${name}`;
  }
  const d = parseDay(startOn);
  if (horizon === "week") return `Week of ${monthDay(startOn)}`;
  if (horizon === "month")
    return d.toLocaleDateString(undefined, { month: "long", year: "numeric" });
  if (horizon === "quarter")
    return `Q${Math.floor(d.getMonth() / 3) + 1} ${d.getFullYear()}`;
  return String(d.getFullYear());
}

/** The goal a task works toward: its own, else its parent's. */
export function goalOf(t: Task, byId: Map<string, Task>): string | undefined {
  return t.goalId ?? (t.parentId ? byId.get(t.parentId)?.goalId : undefined);
}

/** Tasks working toward a goal, cancelled ones left out. */
export function goalTasks(goal: Goal, tasks: Task[]): Task[] {
  const byId = new Map(tasks.map((t) => [t.id, t]));
  return tasks.filter(
    (t) => t.status !== "cancelled" && goalOf(t, byId) === goal.id,
  );
}

/** Where a goal stands: how much is done out of how much. */
export function progress(goal: Goal, tasks: Task[]) {
  let done: number;
  let total: number;
  if (goal.measure === "number") {
    done = Object.values(goal.days).reduce((a, b) => a + b, 0);
    total = goal.target ?? 1;
  } else if (goal.measure === "tasks") {
    const list = goalTasks(goal, tasks);
    done = list.filter((t) => t.status === "done").length;
    total = list.length;
  } else {
    done = goal.status === "achieved" ? 1 : 0;
    total = 1;
  }
  const share = total > 0 ? Math.min(1, done / total) : 0;
  return { done, total, share };
}
export type GoalProgress = ReturnType<typeof progress>;

/** The share that counts as a win: all of a committed goal, 70% of a stretch. */
export const winShare = (goal: Goal) => (goal.stretch ? 0.7 : 1);

export function daysLeft(goal: Goal, today: string): number {
  return Math.max(0, daysBetween(today, goal.endOn));
}

/** Where an even pace would be by the end of `today`, as a share. */
export function expected(goal: Goal, today: string): number {
  const span = daysBetween(goal.startOn, goal.endOn);
  const elapsed = Math.min(
    span,
    Math.max(0, daysBetween(goal.startOn, today) + 1),
  );
  return span > 0 ? elapsed / span : 1;
}

/**
 * How a number or tasks goal is doing against an even pace, in neutral
 * words: "On pace", "2 days ahead" or "6 km to catch up". Never "behind":
 * the gap is something to close.
 */
export function pace(
  goal: Goal,
  p: GoalProgress,
  today: string,
): string | null {
  if (goal.measure === "done" || goal.status !== "active" || !p.total)
    return null;
  if (today < goal.startOn || today >= goal.endOn) return null;
  const span = daysBetween(goal.startOn, goal.endOn);
  const perDay = p.total / span;
  const gap = p.done - expected(goal, today) * p.total;
  if (Math.abs(gap) < perDay / 2) return "On pace";
  if (gap > 0) {
    const days = Math.round(gap / perDay);
    return days === 1 ? "1 day ahead" : `${days} days ahead`;
  }
  // Tasks come whole: a gap of 1.2 tasks is 2 to do.
  const short =
    goal.measure === "tasks" ? String(Math.ceil(-gap)) : formatAmount(-gap);
  const unit =
    goal.measure === "tasks" ? (short === "1" ? "task" : "tasks") : goal.unit;
  return `${short}${unit ? ` ${unit}` : ""} to catch up`;
}

export function formatAmount(n: number): string {
  return Number.isInteger(n) ? String(n) : n.toFixed(n < 10 ? 1 : 0);
}

/** "5.5 / 10 km", "3 of 8 tasks" or "Done". */
export function progressLabel(goal: Goal, p: GoalProgress): string {
  if (goal.measure === "number")
    return `${formatAmount(p.done)} / ${formatAmount(p.total)}${goal.unit ? ` ${goal.unit}` : ""}`;
  if (goal.measure === "tasks")
    return p.total ? `${p.done} of ${p.total} tasks` : "No tasks yet";
  return goal.status === "achieved" ? "Done" : "Not done yet";
}

/** Goals whose period is over and still wait for a verdict. */
export function ended(goals: Goal[], today: string): Goal[] {
  return goals.filter((g) => g.status === "active" && g.endOn <= today);
}

export type SmartKey = "S" | "M" | "A" | "R" | "T";

/**
 * Which of SMART a goal covers, from fields it has anyway: specific with
 * what done looks like, measurable with a number or tasks (or a clear done),
 * achievable with something supporting it or a plan for obstacles, relevant
 * with a why or a bigger goal, time-bound always.
 */
export function smart(
  goal: Pick<Goal, "doneWhen" | "measure" | "plan" | "why" | "parentId">,
  supporting: number,
): Record<SmartKey, boolean> {
  return {
    S: !!goal.doneWhen,
    M: goal.measure !== "done" || !!goal.doneWhen,
    A: supporting > 0 || !!goal.plan,
    R: !!goal.why || !!goal.parentId,
    T: true,
  };
}

export const smartHints: Record<SmartKey, string> = {
  S: "Specific: say what done looks like",
  M: "Measurable: count it, or say when it's done",
  A: "Achievable: link a habit or task, or plan for obstacles",
  R: "Relevant: say why it matters, or link a bigger goal",
  T: "Time-bound: it has a period",
};

/** A goal phrased as something to stop, which works less well than one
 * phrased as something to do. */
export function avoidance(title: string): boolean {
  return /^\s*(stop|quit|no more|don'?t|do not|avoid|less|fewer|never|cut)\b/i.test(
    title,
  );
}

/** Habits supporting a goal, archived ones left out. */
export function goalHabits(goal: Goal, habits: Habit[]): Habit[] {
  return habits.filter((h) => h.goalId === goal.id && !h.endOn);
}

/** Whether a session is effort toward a goal: on it, or on one of its
 * tasks or habits. */
export function forGoal(
  goalId: string,
  s: Session,
  byId: Map<string, Task>,
  habits: Habit[],
): boolean {
  if (s.goalId) return s.goalId === goalId;
  if (s.taskId) {
    const t = byId.get(s.taskId);
    return !!t && goalOf(t, byId) === goalId;
  }
  return (
    !!s.habitId && habits.some((h) => h.id === s.habitId && h.goalId === goalId)
  );
}
