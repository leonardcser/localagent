// Tags nest ("Work::Design"); a top-level tag is an area and colors what it
// tags. Records carry tag ids; paths are for reading and typing.

import type { Tag } from "#lib/api/types.ts";
import { byRank } from "./ordering.ts";

export const SEPARATOR = "::";

/** The levels of a path: "Work::Design" -> ["Work", "Design"]. */
export function tagPath(path: string): string[] {
  return path.split(SEPARATOR).map((s) => s.trim());
}

/** A path to show: "Work / Design". */
export function displayPath(path: string): string {
  return tagPath(path).join(" / ");
}

/** What views need to know about tags; the tags store provides it. */
export interface TagLookup {
  /** The area (top-level tag) of a tag. */
  area(id: string): Tag | undefined;
  /** "Work::Design" of a tag id. */
  path(id: string): string;
}

export interface TagNode {
  tag: Tag;
  children: TagNode[];
}

/** The tag forest in the user's order. */
export function tagTree(tags: Tag[]): TagNode[] {
  const nodes = new Map(tags.map((t) => [t.id, { tag: t, children: [] }]));
  const roots: TagNode[] = [];
  for (const t of tags.toSorted(byRank)) {
    const node = nodes.get(t.id) as TagNode;
    const parent = t.parentId ? nodes.get(t.parentId) : undefined;
    (parent ? parent.children : roots).push(node);
  }
  return roots;
}

/** The URL of an area or nested tag page. */
export function areaHref(path: string): string {
  return `/area/${tagPath(path).map(encodeURIComponent).join("/")}`;
}

/** Splits typed tags ("work, home::garden") into paths. */
export function parseTags(text: string): string[] {
  const paths = text
    .split(",")
    .map((p) => tagPath(p).filter(Boolean).join(SEPARATOR))
    .filter(Boolean);
  return [...new Set(paths)];
}
