import { request } from "./client.ts";
import type { Task, TaskPatch } from "./types.ts";

export async function listTasks(): Promise<Task[]> {
  const res = await request<{ tasks: Task[] }>("GET", "/api/tasks");
  return res.tasks ?? [];
}

export function createTask(task: TaskPatch): Promise<Task> {
  return request<Task>("POST", "/api/tasks", task);
}

/**
 * The server clears a field when it receives null. Fields the UI resets with
 * undefined or an empty string are sent as null, so they are cleared, not dropped.
 */
function clears(patch: TaskPatch): TaskPatch {
  return Object.fromEntries(
    Object.entries(patch).map(([k, v]) => [
      k,
      v === undefined || v === "" ? null : v,
    ]),
  );
}

export function updateTask(id: string, patch: TaskPatch): Promise<Task> {
  return request<Task>(
    "PUT",
    `/api/tasks/${encodeURIComponent(id)}`,
    clears(patch),
  );
}

export function completeTask(id: string): Promise<Task> {
  return request<Task>("POST", `/api/tasks/${encodeURIComponent(id)}/done`);
}

/** `keepalive` lets the delete finish while the page is closing. */
export function deleteTask(id: string, keepalive = false): Promise<void> {
  return request("DELETE", `/api/tasks/${encodeURIComponent(id)}`, undefined, {
    keepalive,
  });
}

export function batchUpdateTasks(ids: string[], patch: TaskPatch) {
  return request<{ updated: Task[]; errors: string[] }>(
    "POST",
    "/api/tasks/batch/update",
    { ids, patch: clears(patch) },
  );
}

export function batchCompleteTasks(ids: string[]) {
  return request<{ completed: Task[]; errors: string[] }>(
    "POST",
    "/api/tasks/batch/complete",
    { ids },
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
