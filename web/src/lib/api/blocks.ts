import { request } from "./client.ts";
import type { Block, BlockPatch } from "./types.ts";

/** Blocks of a task and/or overlapping [start, end) in milliseconds. */
export async function listBlocks(
  filter: { taskId?: string; start?: number; end?: number } = {},
): Promise<Block[]> {
  const query = new URLSearchParams();
  if (filter.taskId) query.set("taskId", filter.taskId);
  if (filter.start !== undefined) query.set("start", String(filter.start));
  if (filter.end !== undefined) query.set("end", String(filter.end));
  const qs = query.size ? `?${query}` : "";
  const res = await request<{ blocks: Block[] }>("GET", `/api/blocks${qs}`);
  return res.blocks;
}

export function createBlock(
  block: Pick<
    Block,
    "id" | "taskId" | "startAtMs" | "endAtMs" | "createdAtMs"
  > & {
    note?: string;
  },
): Promise<Block> {
  return request<Block>("POST", "/api/blocks", block);
}

/** `null` clears the note. */
export function updateBlock(id: string, patch: BlockPatch): Promise<Block> {
  return request<Block>("PUT", `/api/blocks/${encodeURIComponent(id)}`, patch);
}

export function deleteBlock(id: string): Promise<void> {
  return request("DELETE", `/api/blocks/${encodeURIComponent(id)}`);
}
