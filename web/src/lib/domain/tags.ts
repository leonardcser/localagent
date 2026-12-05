// Tags are hierarchical with "::" separators ("heig::s7::cnm"); the top
// levels act as areas.

export function tagPath(tag: string): string[] {
  return tag.split("::");
}

export interface TagNode {
  label: string;
  /** Full tag of this node ("heig::s7"), also its URL path. */
  tag: string;
  children: TagNode[];
}

/** Build the area tree from a flat tag list, sorted alphabetically. */
export function tagTree(tags: Iterable<string>): TagNode[] {
  const root: TagNode[] = [];
  for (const tag of [...tags].sort()) {
    let level = root;
    let path = "";
    for (const part of tagPath(tag)) {
      path = path ? `${path}::${part}` : part;
      let node = level.find((n) => n.label === part);
      if (!node) {
        node = { label: part, tag: path, children: [] };
        level.push(node);
      }
      level = node.children;
    }
  }
  return root;
}

/** True when `tag` is `area` or nested under it. */
export function inArea(tag: string, area: string): boolean {
  return tag === area || tag.startsWith(`${area}::`);
}

export function areaHref(tag: string): string {
  return `/area/${tagPath(tag).map(encodeURIComponent).join("/")}`;
}
