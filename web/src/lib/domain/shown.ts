// What the agent put on the user's screen with its `show` tool. The server
// only checks the request; the app draws the items live from its stores.

import type { ActivityEvent } from "#lib/api/types.ts";

export interface Shown {
  kind: "tasks" | "habits" | "goals";
  /** In display order. Empty for habits: the day's routine. */
  ids: string[];
  /** The habits' day, YYYY-MM-DD; today when missing. */
  day?: string;
  title?: string;
}

const kinds = new Set<string>(["tasks", "habits", "goals"]);

/** The views a successful `show` call in this activity asked for. */
export function shownBy(event: ActivityEvent): Shown | undefined {
  const detail = event.detail;
  if (detail?.tool !== "show" || detail.status !== "success") return;
  const p = detail.params as Record<string, unknown> | undefined;
  if (!p || typeof p.kind !== "string" || !kinds.has(p.kind)) return;
  const ids = Array.isArray(p.ids)
    ? p.ids.filter((id): id is string => typeof id === "string")
    : [];
  return {
    kind: p.kind as Shown["kind"],
    ids,
    day: typeof p.day === "string" ? p.day : undefined,
    title: typeof p.title === "string" ? p.title : undefined,
  };
}

/** Every view shown during a turn, in order. */
export function shownIn(trace: ActivityEvent[]): Shown[] {
  return trace.flatMap((e) => shownBy(e) ?? []);
}
