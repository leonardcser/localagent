import { listAreas, renameTag, setAreaHue } from "#lib/api/areas.ts";
import { reportError } from "#lib/api/client.ts";
import type { Area } from "#lib/api/types.ts";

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
