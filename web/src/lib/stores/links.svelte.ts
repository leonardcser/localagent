import { withoutNulls } from "#lib/api/resource.ts";
import { reportError } from "#lib/api/client.ts";
import { linkApi, listLinks } from "#lib/api/links.ts";
import type { Link, LinkPatch } from "#lib/api/types.ts";
import { Creates, newId } from "./creates.ts";
import { projects } from "./projects.svelte.ts";
import { tags } from "./tags.svelte.ts";
import { Removals } from "./removals.svelte.ts";

const newestFirst = (a: Link, b: Link) => b.createdAt - a.createdAt;

/** Saved links, cached for the app and kept live by the shell. */
class Links {
  all = $state<Link[]>([]);
  loaded = $state(false);
  private removals = new Removals();
  private loading: Promise<void> | null = null;
  private creates = new Creates();

  /** Visible links, newest first. */
  list = $derived(
    this.all.filter((l) => !this.removals.has(l.id)).sort(newestFirst),
  );

  /** Tags in use on visible links. */
  tagIds = $derived([...new Set(this.list.flatMap((l) => l.tagIds))]);

  load(): Promise<void> {
    this.loading ??= this.refresh();
    return this.loading;
  }

  async refresh() {
    try {
      this.all = await listLinks();
      this.loaded = true;
    } catch (err) {
      this.loading = null;
      reportError(err, "Couldn't load links", () => this.load());
    }
  }

  private upsert(link: Link) {
    this.all = this.all.some((l) => l.id === link.id)
      ? this.all.map((l) => (l.id === link.id ? link : l))
      : [...this.all, link];
  }

  /** Saves a link; it shows at once under its final id. */
  add(link: LinkPatch & { url: string }): Link {
    const existing = this.list.find((l) => l.url === link.url);
    if (existing) return existing;
    const now = Date.now();
    const draft: Link = {
      ...withoutNulls<Link>(link),
      url: link.url,
      tagIds: link.tagIds ?? [],
      id: newId(),
      createdAt: now,
      updatedAt: now,
    };
    this.upsert(draft);
    void this.creates.track(draft.id, async () => {
      const drop = () => {
        this.all = this.all.filter((l) => l.id !== draft.id);
        return false;
      };
      if (
        !(await tags.creates.allReady(link.tagIds ?? [])) ||
        (link.projectId && !(await projects.creates.ready(link.projectId)))
      )
        return drop();
      try {
        const created = await linkApi.create({ ...link, id: draft.id });
        if (this.all.some((l) => l.id === created.id)) this.upsert(created);
        return true;
      } catch (err) {
        reportError(err, "Couldn't save the link", () => this.add(link));
        return drop();
      }
    });
    return draft;
  }

  /** Optimistic: the change shows at once and is rolled back on failure. */
  async update(id: string, patch: LinkPatch): Promise<Link | null> {
    const before = this.all.find((l) => l.id === id);
    if (!before) return null;
    this.upsert({ ...before, ...withoutNulls<Link>(patch) });
    if (
      !(await this.creates.ready(id)) ||
      !(await tags.creates.allReady(patch.tagIds ?? [])) ||
      (patch.projectId && !(await projects.creates.ready(patch.projectId)))
    )
      return null;
    try {
      const updated = await linkApi.update(id, patch);
      this.upsert(updated);
      return updated;
    } catch (err) {
      this.upsert(before);
      reportError(err, "Couldn't save the link", () => this.update(id, patch));
      return null;
    }
  }

  /** Hides the link at once; it is deleted unless the toast's Undo is used. */
  remove(id: string) {
    this.removals.remove([id], {
      message: "Link deleted",
      failed: "Couldn't delete the link",
      ready: () => this.creates.ready(id),
      send: (keepalive) => linkApi.remove(id, keepalive),
      drop: () => {
        this.all = this.all.filter((l) => l.id !== id);
      },
    });
  }

  applyEvent(action: "created" | "updated" | "deleted", link: Link) {
    if (action === "deleted")
      this.all = this.all.filter((l) => l.id !== link.id);
    else this.upsert(link);
  }
}

export const links = new Links();
