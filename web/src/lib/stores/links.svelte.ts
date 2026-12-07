import { ApiError, reportError } from "#lib/api/client.ts";
import {
  createLink,
  deleteLink,
  listLinks,
  updateLink,
} from "#lib/api/links.ts";
import type { Link, LinkPatch } from "#lib/api/types.ts";
import { Creates, newId } from "./creates.ts";
import { undoable } from "./undo.ts";

const newestFirst = (a: Link, b: Link) => b.createdAtMs - a.createdAtMs;

/** Saved links, cached for the app and kept live by the shell. */
class Links {
  all = $state<Link[]>([]);
  loaded = $state(false);
  /** Deleted locally, waiting for the Undo toast to expire. */
  private hidden = $state(new Set<string>());
  private loading: Promise<void> | null = null;
  private creates = new Creates();

  /** Visible links, newest first. */
  list = $derived(
    this.all.filter((l) => !this.hidden.has(l.id)).sort(newestFirst),
  );

  tags = $derived([...new Set(this.list.flatMap((l) => l.tags ?? []))].sort());

  /** Loads once; later calls refresh in the background. */
  load(): Promise<void> {
    if (this.loaded) {
      void this.fetch();
      return Promise.resolve();
    }
    this.loading ??= this.fetch();
    return this.loading;
  }

  private async fetch() {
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
    const local = Object.fromEntries(
      Object.entries(link).map(([k, v]) => [k, v ?? undefined]),
    );
    const draft: Link = {
      ...local,
      url: link.url,
      id: newId(),
      createdAtMs: now,
      updatedAtMs: now,
    };
    this.upsert(draft);
    void this.creates.track(draft.id, async () => {
      try {
        const created = await createLink({
          ...link,
          id: draft.id,
          createdAtMs: now,
        });
        if (this.all.some((l) => l.id === created.id)) this.upsert(created);
        return true;
      } catch (err) {
        this.all = this.all.filter((l) => l.id !== draft.id);
        reportError(err, "Couldn't save the link", () => this.add(link));
        return false;
      }
    });
    return draft;
  }

  /** Optimistic: the change shows at once and is rolled back on failure. */
  async update(id: string, patch: LinkPatch): Promise<Link | null> {
    const before = this.all.find((l) => l.id === id);
    if (!before) return null;
    const local = Object.fromEntries(
      Object.entries(patch).map(([k, v]) => [k, v ?? undefined]),
    );
    this.upsert({ ...before, ...local });
    if (!(await this.creates.ready(id))) return null;
    try {
      const updated = await updateLink(id, patch);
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
    this.setHidden(id, true);
    undoable(
      "Link deleted",
      async () => {
        if (!(await this.creates.ready(id))) return;
        try {
          await deleteLink(id);
        } catch (err) {
          if (!(err instanceof ApiError && err.status === 404)) {
            reportError(err, "Couldn't delete the link");
            throw err;
          }
        }
        this.all = this.all.filter((l) => l.id !== id);
        this.setHidden(id, false);
      },
      () => this.setHidden(id, false),
    );
  }

  private setHidden(id: string, on: boolean) {
    const next = new Set(this.hidden);
    if (on) next.add(id);
    else next.delete(id);
    this.hidden = next;
  }

  applyEvent(action: "created" | "updated" | "deleted", link: Link) {
    if (action === "deleted")
      this.all = this.all.filter((l) => l.id !== link.id);
    else this.upsert(link);
  }
}

export const links = new Links();
