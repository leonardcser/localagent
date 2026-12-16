import { goals } from "#lib/stores/goals.svelte.ts";
import { habits } from "#lib/stores/habits.svelte.ts";
import type { SessionOwner } from "#lib/stores/sessions.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";

/** What a session is for, in words: its task, habit or goal, or its title. */
export function sessionLabel(s: SessionOwner): string {
  if (s.taskId) return tasks.byId.get(s.taskId)?.title ?? "Task";
  if (s.habitId)
    return habits.all.find((h) => h.id === s.habitId)?.title ?? "Habit";
  if (s.goalId) return goals.byId.get(s.goalId)?.title ?? "Goal";
  return s.title || "Focus session";
}
