// A task's dates as the UI shows and edits them: local "YYYY-MM-DD" for a
// day, local "YYYY-MM-DDTHH:MM" for a moment. The server keeps days as days
// and moments as UTC milliseconds (dueOn/dueAt, deadlineOn/deadlineAt).

import type { Task, TaskPatch } from "#lib/api/types.ts";
import { localDay } from "./dates.ts";

/** Local "YYYY-MM-DDTHH:MM" of a moment. */
export function localStamp(ms: number): string {
  const d = new Date(ms);
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  return `${localDay(d)}T${hh}:${mm}`;
}

/** The moment of a local "YYYY-MM-DDTHH:MM" (local midnight for a day). */
export function fromLocal(value: string): number {
  const [day, time = "00:00"] = value.split("T");
  const [y, m, d] = day.split("-").map(Number);
  const [hh, mm] = time.split(":").map(Number);
  return new Date(y, m - 1, d, hh, mm).getTime();
}

const local = (on?: string, at?: number) =>
  on ?? (at == null ? undefined : localStamp(at));

/** When the task is planned, in local form. */
export function dueOf(t: Pick<Task, "dueOn" | "dueAt">): string | undefined {
  return local(t.dueOn, t.dueAt);
}

/** When the task must be done by, in local form: its day, time or event start. */
export function deadlineOf(
  t: Pick<Task, "deadlineOn" | "deadlineAt" | "event">,
): string | undefined {
  return (
    local(t.deadlineOn, t.deadlineAt) ??
    local(t.event?.startOn, t.event?.startAt)
  );
}

/** The patch that plans a task at a local day or time; undefined clears it. */
export function dueFields(value?: string): Pick<TaskPatch, "dueOn" | "dueAt"> {
  if (!value) return { dueOn: null, dueAt: null };
  return value.includes("T")
    ? { dueOn: null, dueAt: fromLocal(value) }
    : { dueOn: value, dueAt: null };
}

/** The patch that sets a deadline at a local day or time; undefined clears it. */
export function deadlineFields(
  value?: string,
): Pick<TaskPatch, "deadlineOn" | "deadlineAt" | "eventId"> {
  if (!value) return { deadlineOn: null, deadlineAt: null, eventId: null };
  return value.includes("T")
    ? { deadlineOn: null, deadlineAt: fromLocal(value), eventId: null }
    : { deadlineOn: value, deadlineAt: null, eventId: null };
}
