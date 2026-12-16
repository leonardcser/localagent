import type { Session, SessionPatch, Task } from "#lib/api/types.ts";

/** A span of time; open while it has no end. */
type Span = Pick<Session, "startAt" | "endAt">;

/** Milliseconds of spans inside `[from, to)`; a running one counts until `now`. */
export function spent<T extends Span>(
  list: T[],
  from: number,
  to: number,
  now: number,
  keep: (s: T) => boolean = () => true,
): number {
  let ms = 0;
  for (const s of list) {
    if (!keep(s)) continue;
    const start = Math.max(from, s.startAt);
    const end = Math.min(to, s.endAt ?? now);
    if (end > start) ms += end - start;
  }
  return ms;
}

/** Milliseconds of timed calendar blocks inside `[from, to)`. */
export function blocked(
  list: { start: number; end: number; startOn?: string }[],
  from: number,
  to: number,
): number {
  return spent(
    list
      .filter((o) => !o.startOn)
      .map((o) => ({ startAt: o.start, endAt: o.end })),
    from,
    to,
    to,
  );
}

/** What a session is for: one task, habit, goal or project, else its title. */
export type SessionOwner = Pick<
  SessionPatch,
  "taskId" | "habitId" | "goalId" | "projectId" | "title"
>;

/** Just what `s` is for. */
export function ownerOf(s: SessionOwner): SessionOwner {
  if (s.taskId) return { taskId: s.taskId };
  if (s.habitId) return { habitId: s.habitId };
  if (s.goalId) return { goalId: s.goalId };
  if (s.projectId) return { projectId: s.projectId };
  return { title: s.title ?? undefined };
}

/** Whether `s` is for a task, habit, goal or project rather than a title. */
export const isOwned = (s: SessionOwner) =>
  !!(s.taskId || s.habitId || s.goalId || s.projectId);

/** Whether two sessions are for the same thing; untitled ones all match. */
export function sameOwner(a: SessionOwner, b: SessionOwner): boolean {
  const [x, y] = [ownerOf(a), ownerOf(b)];
  return (
    x.taskId === y.taskId &&
    x.habitId === y.habitId &&
    x.goalId === y.goalId &&
    x.projectId === y.projectId &&
    (x.title || "") === (y.title || "")
  );
}

/** A running timer: "4:05", "25:14" or "1:02:03". */
export function timer(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = String(total % 60).padStart(2, "0");
  return h ? `${h}:${String(m).padStart(2, "0")}:${s}` : `${m}:${s}`;
}

/**
 * How estimates held up on tasks finished in `[from, to)`, as a ratio of time
 * spent to time estimated: above 1 means things take longer than planned.
 * Tasks without both an estimate and time spent don't count.
 */
export function accuracy(
  list: Task[],
  from: number,
  to: number,
  spentOn: (taskId: string) => number,
) {
  const both = list
    .filter(
      (t) =>
        t.status === "done" &&
        t.closedAt !== undefined &&
        t.closedAt >= from &&
        t.closedAt < to,
    )
    .map((t) => ({
      planned: (t.estimateMinutes ?? 0) * 60_000,
      actual: spentOn(t.id),
    }))
    .filter((p) => p.planned > 0 && p.actual > 0);
  const planned = both.reduce((a, p) => a + p.planned, 0);
  const actual = both.reduce((a, p) => a + p.actual, 0);
  return {
    items: both.length,
    planned,
    actual,
    ratio: planned ? actual / planned : null,
  };
}

/** "takes 40% longer than planned", "takes 20% less", or "on estimate". */
export function accuracyLabel(ratio: number): string {
  const percent = Math.round((ratio - 1) * 100);
  if (Math.abs(percent) < 10) return "on estimate";
  return percent > 0
    ? `takes ${percent}% longer than planned`
    : `takes ${-percent}% less than planned`;
}
