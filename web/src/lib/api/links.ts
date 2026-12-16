import { request } from "./client.ts";
import { resource } from "./resource.ts";
import type { Link, LinkPatch } from "./types.ts";

export const linkApi = resource<Link, LinkPatch>("/api/links");

export async function listLinks(): Promise<Link[]> {
  return (await request<{ links: Link[] }>("GET", "/api/links")).links;
}
