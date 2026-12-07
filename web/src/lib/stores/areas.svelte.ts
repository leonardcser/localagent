import { deleteTag, listAreas, renameTag, setAreaHue } from "#lib/api/areas.ts";
import { reportError } from "#lib/api/client.ts";
import type { Area } from "#lib/api/types.ts";
import { inArea, tagPath } from "#lib/domain/tags.ts";
import { links } from "./links.svelte.ts";
import { tasks } from "./tasks.svelte.ts";
import { undoable } from "./undo.ts";

/** The colors chosen for areas, kept live by the shell. */
class Areas {
  private hues = $state(new Map<string, number>());

  /** The chosen hue of an area, if any. */
  hue(area: string): number | undefined {
    return this.hues.get(area);
  }

  async load() {
    try {
      this.apply(await listAreas());
    } catch (err) {
      reportError(err, "Couldn't load area colors", () => this.load());
    }
  }

  apply(list: Area[]) {
    this.hues = new Map(list.map((a) => [a.name, a.hue]));
  }

  /** Sets an area's hue, or restores its default with `null`. */
  async setHue(area: string, hue: number | null) {
    const before = this.hues;
    const next = new Map(before);
    if (hue === null) next.delete(area);
    else next.set(area, hue);
    this.hues = next;
    try {
      await setAreaHue(area, hue);
    } catch (err) {
      this.hues = before;
      reportError(err, "Couldn't change the color");
    }
  }

  /**
   * Removes a tag and its nested tags from every task and link; they leave
   * the area at once and the server call waits for Undo.
   */
  remove(tag: string) {
    const tagged = (tags?: string[]) => tags?.some((t) => inArea(t, tag));
    const strip = (tags?: string[]) => tags?.filter((t) => !inArea(t, tag));
    const taskBefore = tasks.all.filter((t) => tagged(t.tags));
    const linkBefore = links.all.filter((l) => tagged(l.tags));
    const hues = this.hues;
    for (const t of taskBefore)
      tasks.applyEvent("updated", { ...t, tags: strip(t.tags) });
    for (const l of linkBefore)
      links.applyEvent("updated", { ...l, tags: strip(l.tags) });
    if (hues.has(tag)) {
      const next = new Map(hues);
      next.delete(tag);
      this.hues = next;
    }
    const revert = () => {
      for (const t of taskBefore) tasks.applyEvent("updated", t);
      for (const l of linkBefore) links.applyEvent("updated", l);
      this.hues = hues;
    };
    undoable(
      `Deleted area "${tagPath(tag).at(-1)}"`,
      () =>
        deleteTag(tag).catch((err) => {
          reportError(err, "Couldn't delete the area");
          throw err;
        }),
      revert,
    );
  }

  /** Renames a tag everywhere; tasks and links follow through live events. */
  async rename(from: string, to: string): Promise<boolean> {
    try {
      await renameTag(from, to);
      return true;
    } catch (err) {
      reportError(err, "Couldn't rename the area");
      return false;
    }
  }
}

export const areas = new Areas();
