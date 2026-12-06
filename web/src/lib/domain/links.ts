// Pure helpers for saved links: parsing pasted text, display labels, search.

import type { Link } from "#lib/api/types.ts";

const urlInText = /\bhttps?:\/\/[^\s<>"']+/i;
const bareDomain = /^(?:[a-z0-9-]+\.)+[a-z]{2,}(?::\d+)?(?:[/?#]\S*)?$/i;

/**
 * The URL in pasted or typed text: the first http(s) URL anywhere in it, or
 * the whole text when it is a bare domain ("example.com/page"). Trailing
 * punctuation from prose is dropped.
 */
export function extractUrl(text: string): string | null {
  const trimmed = text.trim();
  const found = trimmed.match(urlInText)?.[0];
  const candidate = found
    ? found.replace(/[.,;:!?)\]]+$/, "")
    : bareDomain.test(trimmed)
      ? `https://${trimmed}`
      : null;
  if (!candidate) return null;
  try {
    return new URL(candidate).href;
  } catch {
    return null;
  }
}

/** "www.example.com" -> "example.com"; the raw text when it is not a URL. */
export function hostname(url: string): string {
  try {
    return new URL(url).hostname.replace(/^www\./, "");
  } catch {
    return url;
  }
}

/** A readable stand-in for a missing title: host and path, no scheme. */
export function prettyUrl(url: string): string {
  try {
    const u = new URL(url);
    const path = decodeURIComponent(u.pathname).replace(/\/+$/, "");
    return `${u.hostname.replace(/^www\./, "")}${path}${u.search}`;
  } catch {
    return url;
  }
}

export function linkTitle(link: Pick<Link, "url" | "title">): string {
  return link.title?.trim() || prettyUrl(link.url);
}

/** Case-insensitive match on title, URL, note and tags. */
export function matchesLink(link: Link, query: string): boolean {
  const q = query.trim().toLowerCase();
  if (!q) return true;
  return [link.title, link.url, link.description, ...(link.tags ?? [])].some(
    (field) => field?.toLowerCase().includes(q),
  );
}

/**
 * Links matching `query` for the palette, best first: title matches (exact,
 * prefix, word start, anywhere) before host, URL, note and tag matches.
 */
export function searchLinks(all: Link[], query: string, limit = 5): Link[] {
  const q = query.trim().toLowerCase();
  if (!q) return [];
  const score = (link: Link) => {
    const title = linkTitle(link).toLowerCase();
    if (title === q) return 5;
    if (title.startsWith(q)) return 4;
    if (title.includes(` ${q}`)) return 3;
    if (title.includes(q)) return 2;
    return matchesLink(link, q) ? 1 : 0;
  };
  return all
    .map((link) => ({ link, s: score(link) }))
    .filter((x) => x.s > 0)
    .sort((a, b) => b.s - a.s || b.link.createdAtMs - a.link.createdAtMs)
    .slice(0, limit)
    .map((x) => x.link);
}

/** "a, b ,, c" -> ["a", "b", "c"], deduplicated. */
export function parseTags(text: string): string[] {
  return [
    ...new Set(
      text
        .split(",")
        .map((t) => t.trim())
        .filter(Boolean),
    ),
  ];
}
