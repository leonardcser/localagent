import { request } from "./client.ts";
import { resource } from "./resource.ts";
import type { Tag, TagPatch } from "./types.ts";

/** Deleting a tag removes it and the tags under it from everything. */
export const tagApi = resource<Tag, TagPatch>("/api/tags");

export async function listTags(): Promise<Tag[]> {
  return (await request<{ tags: Tag[] }>("GET", "/api/tags")).tags;
}
