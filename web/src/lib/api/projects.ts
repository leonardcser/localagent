import { request } from "./client.ts";
import { resource } from "./resource.ts";
import type { Project, ProjectPatch } from "./types.ts";

export const projectApi = resource<Project, ProjectPatch>("/api/projects");

export async function listProjects(): Promise<Project[]> {
  return (await request<{ projects: Project[] }>("GET", "/api/projects"))
    .projects;
}
