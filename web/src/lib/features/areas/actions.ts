// Tag management shared by the sidebar and the area menu: reorder, nest and
// delete tags along with what they tag.

import type { Tag } from "#lib/api/types.ts";
import { byRank, lastRank, rankBeside } from "#lib/domain/ordering.ts";
import { entries } from "#lib/stores/entries.svelte.ts";
import { links } from "#lib/stores/links.svelte.ts";
import { tags } from "#lib/stores/tags.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";

/** The tag's siblings in order, itself included. */
export function siblings(tag: Tag): Tag[] {
  return tags.children(tag.parentId).toSorted(byRank);
}

/** Moves a tag one place up (-1) or down (1) among its siblings. */
export function shift(tag: Tag, step: -1 | 1) {
  const list = siblings(tag);
  const i = list.findIndex((t) => t.id === tag.id);
  const other = list[i + step];
  if (!other) return;
  const ranks = list.filter((t) => t.id !== tag.id).map((t) => t.rank);
  const rank =
    step < 0
      ? rankBeside(ranks, undefined, other.rank)
      : rankBeside(ranks, other.rank);
  void tags.update(tag.id, { rank });
}

/** Tags a tag can move under: any outside its own subtree. */
export function parentsFor(tag: Tag): Tag[] {
  const own = tags.subtree(tag.id);
  return tags.all
    .filter((t) => !own.has(t.id) && t.id !== tag.parentId)
    .toSorted((a, b) => tags.path(a.id).localeCompare(tags.path(b.id)));
}

/** Nests a tag, with the tags under it, last under `parentId` (top level when undefined). */
export function nest(tag: Tag, parentId: string | undefined) {
  const rank = lastRank(tags.children(parentId).map((t) => t.rank));
  void tags.update(tag.id, { parentId: parentId ?? null, rank });
}

/** Deletes a tag with its nested tags, removing them from tagged records until Undo. */
export function deleteTag(tag: Tag) {
  tags.remove(tag.id, (gone) => {
    const restores = [
      untag(tasks.all, (t) => tasks.applyEvent("updated", t)),
      untag(links.all, (l) => links.applyEvent("updated", l)),
      untag(entries.entries, (e) => entries.applyEvent("updated", e)),
    ];
    return () => {
      for (const restore of restores) restore();
    };

    function untag<T extends { tagIds: string[] }>(
      list: T[],
      apply: (item: T) => void,
    ) {
      const hit = list.filter((x) => x.tagIds.some((id) => gone.has(id)));
      for (const x of hit)
        apply({ ...x, tagIds: x.tagIds.filter((id) => !gone.has(id)) });
      return () => {
        for (const x of hit) apply(x);
      };
    }
  });
}
