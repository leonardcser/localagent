import type { Project, ProjectStatus, Task } from "#lib/api/types.ts";

/** The project a task belongs to: its own, else its parent's. */
export function projectOf(
  t: Task,
  byId: Map<string, Task>,
): string | undefined {
  return (
    t.projectId ?? (t.parentId ? byId.get(t.parentId)?.projectId : undefined)
  );
}

export const projectStatuses: ProjectStatus[] = ["active", "paused", "done"];

export const statusLabels: Record<ProjectStatus, string> = {
  active: "Active",
  paused: "Paused",
  done: "Done",
};

/** By title, as people look for them. */
export const byTitle = (a: Project, b: Project) =>
  a.title.localeCompare(b.title, undefined, { sensitivity: "base" });

/** A project's page. */
export const projectHref = (id: string) => `/projects/${id}`;
