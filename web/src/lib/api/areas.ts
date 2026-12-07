import { request } from "./client.ts";
import type { Area } from "./types.ts";

export async function listAreas(): Promise<Area[]> {
  const res = await request<{ areas: Area[] }>("GET", "/api/areas");
  return res.areas;
}

/** `null` restores the color derived from the name. */
export function setAreaHue(name: string, hue: number | null): Promise<void> {
  return request("PUT", `/api/areas/${encodeURIComponent(name)}`, { hue });
}

/** Removes a tag and the tags nested under it from every task and link. */
export function deleteTag(tag: string): Promise<void> {
  return request("POST", "/api/tags/delete", { tag });
}

/** Renames a tag and the tags nested under it, on every task and link. */
export function renameTag(from: string, to: string): Promise<void> {
  return request("POST", "/api/tags/rename", { from, to });
}
