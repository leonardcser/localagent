import { request } from "./client.ts";
import type { ImageJob, ImageModels } from "./types.ts";

export function imageModels(): Promise<ImageModels> {
  return request<ImageModels>("GET", "/api/image/models");
}

/** Frees the GPU memory the image service holds. */
export function unloadImageModel(): Promise<unknown> {
  return request("POST", "/api/image/unload");
}

export interface GenerateParams {
  model: string;
  prompt: string;
  negative_prompt?: string;
  width?: number;
  height?: number;
  seed?: number;
  steps?: number;
  guidance_scale?: number;
  count?: number;
}

/** Queues a job and returns its id; poll getImageJob until done or error. */
export async function generateImage(params: GenerateParams): Promise<string> {
  const res = await request<{ id: string }>(
    "POST",
    "/api/image/generate",
    params,
  );
  return res.id;
}

function sourceForm(images: Blob[], fields: Record<string, unknown>) {
  const form = new FormData();
  for (const img of images) form.append("images[]", img);
  for (const [k, v] of Object.entries(fields))
    if (v !== undefined && v !== "") form.append(k, String(v));
  return form;
}

export async function editImage(
  images: Blob[],
  params: Omit<GenerateParams, "width" | "height">,
): Promise<string> {
  const res = await request<{ id: string }>(
    "POST",
    "/api/image/edit",
    sourceForm(images, { ...params }),
  );
  return res.id;
}

export async function upscaleImage(
  images: Blob[],
  params: { model: string; scale?: number },
): Promise<string> {
  const res = await request<{ id: string }>(
    "POST",
    "/api/image/upscale",
    sourceForm(images, params),
  );
  return res.id;
}

export async function listImageJobs(): Promise<ImageJob[]> {
  const res = await request<{ jobs: ImageJob[] }>("GET", "/api/image/jobs");
  return res.jobs;
}

export function getImageJob(id: string): Promise<ImageJob> {
  return request<ImageJob>("GET", `/api/image/jobs/${encodeURIComponent(id)}`);
}

export function deleteImageJob(id: string): Promise<void> {
  return request("DELETE", `/api/image/jobs/${encodeURIComponent(id)}`);
}

/** Deletes one result; the job goes away with its last image. */
export async function deleteImageResult(
  id: string,
  index: number,
  keepalive = false,
): Promise<number> {
  const res = await request<{ image_count: number }>(
    "DELETE",
    `/api/image/result/${encodeURIComponent(id)}/${index}`,
    undefined,
    { keepalive },
  );
  return res.image_count;
}

export function imageResultUrl(id: string, index: number): string {
  return `/api/image/result/${encodeURIComponent(id)}/${index}`;
}

export function imageSourceUrl(id: string, index: number): string {
  return `/api/image/source/${encodeURIComponent(id)}/${index}`;
}
