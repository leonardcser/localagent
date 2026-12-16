import { request } from "./client.ts";
import { resource } from "./resource.ts";
import type { Session, SessionPatch } from "./types.ts";

export const sessionApi = resource<Session, SessionPatch>("/api/sessions");

/** Sessions overlapping `[start, end)` and the running one. */
export async function listSessions(start: number, end: number) {
  return (
    await request<{ sessions: Session[] }>(
      "GET",
      `/api/sessions?start=${start}&end=${end}`,
    )
  ).sessions;
}

/** Starts a session now, stopping the running one; a block running now for
 * the same task, habit or project is linked. */
export function startSession(patch: SessionPatch & { id: string }) {
  return request<Session>("POST", "/api/sessions/start", patch);
}

/** Milliseconds of finished sessions on each task, on each project directly
 * or through its tasks, and toward each goal in its period. */
export interface SessionTotals {
  tasks: Record<string, number>;
  goals: Record<string, number>;
  projects: Record<string, number>;
}

export function sessionTotals() {
  return request<SessionTotals>("GET", "/api/sessions/totals");
}

export function stopSession() {
  return request<{ session: Session | null }>("POST", "/api/sessions/stop");
}
