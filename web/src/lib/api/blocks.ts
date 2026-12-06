import { request } from "./client.ts";
import type { Block, BlockPatch } from "./types.ts";

export async function listBlocks(): Promise<Block[]> {
  const res = await request<{ blocks: Block[] }>("GET", "/api/blocks");
  return res.blocks ?? [];
}

export function createBlock(
  block: Pick<Block, "taskId" | "startAtMs" | "endAtMs"> & { note?: string },
): Promise<Block> {
  return request<Block>("POST", "/api/blocks", block);
}

export function updateBlock(id: string, patch: BlockPatch): Promise<Block> {
  return request<Block>("PUT", `/api/blocks/${encodeURIComponent(id)}`, patch);
}

export function deleteBlock(id: string): Promise<void> {
  return request("DELETE", `/api/blocks/${encodeURIComponent(id)}`);
}
