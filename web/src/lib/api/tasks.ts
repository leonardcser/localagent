import { request } from "./client.ts";
import type { Task, TaskPatch } from "./types.ts";

export async function listTasks(): Promise<Task[]> {
  const res = await request<{ tasks: Task[] }>("GET", "/api/tasks");
  return res.tasks ?? [];
}

export function createTask(task: TaskPatch): Promise<Task> {
  return request<Task>("POST", "/api/tasks", task);
}

export function updateTask(id: string, patch: TaskPatch): Promise<Task> {
  return request<Task>("PUT", `/api/tasks/${encodeURIComponent(id)}`, patch);
}

export function completeTask(id: string): Promise<Task> {
  return request<Task>("POST", `/api/tasks/${encodeURIComponent(id)}/done`);
}

export function deleteTask(id: string): Promise<void> {
  return request("DELETE", `/api/tasks/${encodeURIComponent(id)}`);
}

export function batchUpdateTasks(ids: string[], patch: TaskPatch) {
  return request<{ updated: Task[]; errors: string[] }>(
    "POST",
    "/api/tasks/batch/update",
    { ids, patch },
  );
}

export function batchCompleteTasks(ids: string[]) {
  return request<{ completed: Task[]; errors: string[] }>(
    "POST",
    "/api/tasks/batch/complete",
    { ids },
  );
}

export function batchDeleteTasks(ids: string[]) {
  return request<{ deleted: string[]; errors: string[] }>(
    "POST",
    "/api/tasks/batch/delete",
    { ids },
  );
}
