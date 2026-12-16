import { request } from "./client.ts";
import { resource } from "./resource.ts";
import type { Goal, GoalPatch } from "./types.ts";

export const goalApi = resource<Goal, GoalPatch>("/api/goals");

export async function listGoals(): Promise<Goal[]> {
  return (await request<{ goals: Goal[] }>("GET", "/api/goals")).goals;
}

/** Sets the progress logged on `day` toward a number goal; 0 clears it. */
export function logGoal(id: string, day: string, amount: number) {
  return request<Goal>(
    "PUT",
    `/api/goals/${encodeURIComponent(id)}/days/${day}`,
    { amount },
  );
}

/** Moves a goal to the next period of its horizon, progress kept. */
export function nextPeriod(id: string) {
  return request<Goal>("POST", `/api/goals/${encodeURIComponent(id)}/next`);
}
