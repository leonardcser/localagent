import {
  createBlock,
  deleteBlock,
  listBlocks,
  updateBlock,
} from "#lib/api/blocks.ts";
import { reportError } from "#lib/api/client.ts";
import type { Block, BlockPatch } from "#lib/api/types.ts";

/**
 * Time blocks, cached for the app and kept live by the shell. There are few
 * of them, so the whole set is loaded once instead of by visible range.
 */
class Blocks {
  all = $state<Block[]>([]);
  loaded = $state(false);

  private loading: Promise<void> | null = null;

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
      this.all = await listBlocks();
      this.loaded = true;
    } catch (err) {
      this.loading = null;
      reportError(err, "Couldn't load time blocks", () => this.load());
    }
  }

  private replace(block: Block) {
    this.all = this.all.map((b) => (b.id === block.id ? block : b));
  }

  async add(
    block: Pick<Block, "taskId" | "startAtMs" | "endAtMs"> & { note?: string },
  ): Promise<Block | null> {
    try {
      const created = await createBlock(block);
      if (!this.all.some((b) => b.id === created.id))
        this.all = [...this.all, created];
      return created;
    } catch (err) {
      reportError(err, "Couldn't add the block", () => this.add(block));
      return null;
    }
  }

  /** Optimistic: the block moves at once and snaps back on failure. */
  async update(id: string, patch: BlockPatch): Promise<Block | null> {
    const before = this.all.find((b) => b.id === id);
    if (before) {
      const { note, ...rest } = patch;
      this.replace({
        ...before,
        ...rest,
        ...(note !== undefined && { note: note ?? undefined }),
      });
    }
    try {
      const updated = await updateBlock(id, patch);
      this.replace(updated);
      return updated;
    } catch (err) {
      if (before) this.replace(before);
      reportError(err, "Couldn't save the block", () => this.update(id, patch));
      return null;
    }
  }

  async remove(id: string): Promise<boolean> {
    const before = this.all;
    this.all = this.all.filter((b) => b.id !== id);
    try {
      await deleteBlock(id);
      return true;
    } catch (err) {
      this.all = before;
      reportError(err, "Couldn't delete the block", () => this.remove(id));
      return false;
    }
  }

  applyEvent(action: "created" | "updated" | "deleted", block: Block) {
    if (action === "deleted")
      this.all = this.all.filter((b) => b.id !== block.id);
    else if (this.all.some((b) => b.id === block.id)) this.replace(block);
    else this.all = [...this.all, block];
  }
}

export const blocks = new Blocks();
