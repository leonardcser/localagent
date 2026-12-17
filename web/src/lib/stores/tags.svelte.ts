import { withoutNulls } from "#lib/api/resource.ts";
import { reportError } from "#lib/api/client.ts";
import { listTags, tagApi } from "#lib/api/tags.ts";
import type { Tag, TagPatch } from "#lib/api/types.ts";
import { lastRank } from "#lib/domain/ordering.ts";
import { SEPARATOR, tagPath, tagTree } from "#lib/domain/tags.ts";
import { Creates, newId } from "./creates.ts";
import { undoable } from "./undo.ts";

/**
 * All tags, cached for the app and kept live by the shell. Changes are
 * optimistic; a new tag has its final id at once and records that use it
 * wait until the server has it (see `creates`).
 */
class Tags {
  all = $state<Tag[]>([]);
  loaded = $state(false);
  readonly creates = new Creates();
  private loading: Promise<void> | null = null;

  byId = $derived(new Map(this.all.map((t) => [t.id, t])));
  tree = $derived(tagTree(this.all));
  /** Lower-cased paths to tags; names compare without case, as on the server. */
  private byPath = $derived(
    new Map(this.all.map((t) => [this.pathOf(t).toLowerCase(), t])),
  );

  load(): Promise<void> {
    this.loading ??= this.refresh();
    return this.loading;
  }

  async refresh() {
    try {
      this.all = await listTags();
      this.loaded = true;
    } catch (err) {
      this.loading = null;
      reportError(err, "Couldn't load tags", () => this.load());
    }
  }

  private pathOf(t: Tag): string {
    const names = [t.name];
    let parent = t.parentId ? this.byId.get(t.parentId) : undefined;
    while (parent) {
      names.unshift(parent.name);
      parent = parent.parentId ? this.byId.get(parent.parentId) : undefined;
    }
    return names.join(SEPARATOR);
  }

  /** "Work::Design" of a tag id; "" for an unknown id. */
  path(id: string): string {
    const t = this.byId.get(id);
    return t ? this.pathOf(t) : "";
  }

  /** The tag at a path, if it exists. */
  find(path: string): Tag | undefined {
    return this.byPath.get(tagPath(path).join(SEPARATOR).toLowerCase());
  }

  /** The area (top-level tag) of a tag. */
  area(id: string): Tag | undefined {
    let t = this.byId.get(id);
    while (t?.parentId) t = this.byId.get(t.parentId);
    return t;
  }

  /** The tag and every tag nested under it. */
  subtree(id: string): Set<string> {
    const out = new Set([id]);
    for (let grew = true; grew; ) {
      grew = false;
      for (const t of this.all)
        if (t.parentId && out.has(t.parentId) && !out.has(t.id)) {
          out.add(t.id);
          grew = true;
        }
    }
    return out;
  }

  children(parentId?: string): Tag[] {
    return this.all.filter((t) => t.parentId === parentId);
  }

  /** The ids of tag paths, creating the levels that don't exist yet. */
  ensure(paths: string[]): string[] {
    return paths.map((path) => {
      let parent: Tag | undefined;
      for (const name of tagPath(path).filter(Boolean)) {
        const found = this.all.find(
          (t) =>
            t.parentId === parent?.id &&
            t.name.toLowerCase() === name.toLowerCase(),
        );
        parent = found ?? this.add({ name, parentId: parent?.id });
      }
      if (!parent) throw new Error(`invalid tag ${path}`);
      return parent.id;
    });
  }

  /** Adds a tag at the end of its siblings; it shows at once under its final id. */
  add(input: { name: string; parentId?: string; hue?: number }): Tag {
    const now = Date.now();
    const rank = lastRank(this.children(input.parentId).map((t) => t.rank));
    const tag: Tag = {
      ...input,
      id: newId(),
      rank,
      path: "",
      createdAt: now,
      updatedAt: now,
    };
    tag.path = this.pathOf(tag);
    this.all = [...this.all, tag];
    void this.creates.track(tag.id, async () => {
      if (input.parentId && !(await this.creates.ready(input.parentId)))
        return this.drop(tag.id);
      try {
        this.upsert(await tagApi.create({ ...input, id: tag.id, rank }));
        return true;
      } catch (err) {
        reportError(err, "Couldn't add the tag");
        return this.drop(tag.id);
      }
    });
    return tag;
  }

  private drop(id: string): false {
    this.all = this.all.filter((t) => t.id !== id);
    return false;
  }

  private upsert(tag: Tag) {
    this.all = this.all.some((t) => t.id === tag.id)
      ? this.all.map((t) => (t.id === tag.id ? tag : t))
      : [...this.all, tag];
  }

  /** Renames, recolors or moves a tag; `null` hue restores the default color. */
  async update(id: string, patch: TagPatch): Promise<boolean> {
    const before = this.byId.get(id);
    if (!before) return false;
    this.upsert({ ...before, ...withoutNulls<Tag>(patch) });
    if (!(await this.creates.ready(id))) return false;
    try {
      this.upsert(await tagApi.update(id, patch));
      return true;
    } catch (err) {
      this.upsert(before);
      reportError(err, "Couldn't change the tag");
      return false;
    }
  }

  /**
   * Deletes a tag with the tags under it, removing them from everything
   * tagged. They disappear at once; the server call waits for Undo.
   * `untag` hides them on records now and returns how to put them back.
   */
  remove(id: string, untag: (gone: Set<string>) => () => void) {
    const gone = this.subtree(id);
    const before = this.all;
    const name = this.byId.get(id)?.name ?? "";
    this.all = this.all.filter((t) => !gone.has(t.id));
    const restore = untag(gone);
    undoable(
      `${name} deleted`,
      async (keepalive) => {
        if (!(await this.creates.ready(id))) return;
        try {
          await tagApi.remove(id, keepalive);
        } catch (err) {
          reportError(err, "Couldn't delete the tag");
          throw err;
        }
      },
      () => {
        this.all = before;
        restore();
      },
    );
  }

  applyEvent(action: "created" | "updated" | "deleted", tag: Tag) {
    if (action === "deleted")
      this.all = this.all.filter((t) => t.id !== tag.id);
    else this.upsert(tag);
  }
}

export const tags = new Tags();
