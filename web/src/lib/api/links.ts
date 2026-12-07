import { request } from "./client.ts";
import type { Link, LinkPatch } from "./types.ts";

export async function listLinks(tag?: string): Promise<Link[]> {
  const qs = tag ? `?tag=${encodeURIComponent(tag)}` : "";
  const res = await request<{ links: Link[] }>("GET", `/api/links${qs}`);
  return res.links;
}

export function createLink(
  link: LinkPatch & { id: string; url: string; createdAtMs: number },
): Promise<Link> {
  return request<Link>("POST", "/api/links", link);
}

/** `null` clears a field. */
export function updateLink(id: string, patch: LinkPatch): Promise<Link> {
  return request<Link>("PUT", `/api/links/${encodeURIComponent(id)}`, patch);
}

export function deleteLink(id: string): Promise<void> {
  return request("DELETE", `/api/links/${encodeURIComponent(id)}`);
}
