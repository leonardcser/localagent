import { request } from "./client.ts";
import { resource } from "./resource.ts";
import type { Project, ProjectPatch } from "./types.ts";

export const projectApi = resource<Project, ProjectPatch>("/api/projects");

export async function listProjects(): Promise<Project[]> {
  return (await request<{ projects: Project[] }>("GET", "/api/projects"))
    .projects;
}

/** Where a project's picture is; each version has its own address. */
export const projectImage = (p: Pick<Project, "id" | "image">) =>
  `/api/projects/${p.id}/image?v=${p.image}`;

/** What a project shows instead of its icon: a picture, a site's icon, or
 * nothing (its icon again). */
export type Picture = { file: Blob } | { site: string } | null;

export function setPicture(id: string, picture: Picture): Promise<Project> {
  const path = `/api/projects/${id}/image`;
  if (!picture) return request<Project>("DELETE", path);
  if ("site" in picture)
    return request<Project>("POST", `${path}/site`, { url: picture.site });
  const form = new FormData();
  form.append("file", picture.file);
  return request<Project>("PUT", path, form);
}
