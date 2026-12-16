import { request } from "./client.ts";
import { resource } from "./resource.ts";
import type { Task, TaskPatch } from "./types.ts";

export const taskApi = resource<Task, TaskPatch>("/api/tasks");

/** Every task, with how many of a day's focus tasks win it. */
export function listTasks() {
  return request<{ tasks: Task[]; focusTarget: number }>("GET", "/api/tasks");
}

export function setFocusTarget(target: number) {
  return request("PUT", "/api/tasks/focus-target", { target });
}

/** Applies one change to each task on its own; failures come back per id. */
export function batchUpdateTasks(ids: string[], patch: TaskPatch) {
  return request<{ updated: Task[]; errors: string[] }>(
    "POST",
    "/api/tasks/batch/update",
    { ids, patch },
  );
}

export function batchDeleteTasks(ids: string[], keepalive = false) {
  return request<{ deleted: string[]; errors: string[] }>(
    "POST",
    "/api/tasks/batch/delete",
    { ids },
    { keepalive },
  );
}
