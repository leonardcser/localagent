import { goals } from "#lib/stores/goals.svelte.ts";
import { habits } from "#lib/stores/habits.svelte.ts";
import { projects } from "#lib/stores/projects.svelte.ts";
import type { SessionOwner } from "#lib/domain/sessions.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";

/** What a session is for, in words: its task, habit, goal or project, or its
 * title. */
export function sessionLabel(s: SessionOwner): string {
  if (s.taskId) return tasks.byId.get(s.taskId)?.title ?? "Task";
  if (s.habitId)
    return habits.all.find((h) => h.id === s.habitId)?.title ?? "Habit";
  if (s.goalId) return goals.byId.get(s.goalId)?.title ?? "Goal";
  if (s.projectId) return projects.byId.get(s.projectId)?.title ?? "Project";
  return s.title || "Focus session";
}
