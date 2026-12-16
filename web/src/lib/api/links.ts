import { request } from "./client.ts";
import { resource } from "./resource.ts";
import type { Link, LinkPatch } from "./types.ts";

export const linkApi = resource<Link, LinkPatch>("/api/links");

export async function listLinks(): Promise<Link[]> {
  return (await request<{ links: Link[] }>("GET", "/api/links")).links;
}

/** The icon of the site `url` is on (a GitHub owner's avatar); missing when
 * the site has none. */
export const siteIcon = (url: string) =>
  `/api/site-icon?url=${encodeURIComponent(url)}`;
