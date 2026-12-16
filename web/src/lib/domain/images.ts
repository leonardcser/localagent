// Pure logic for the image studio: size presets and the gallery layout.

import type { ImageJob } from "#lib/api/types.ts";
import { dayHeading, localDay } from "./dates.ts";

export interface SizePreset {
  id: string;
  label: string;
  width: number;
  height: number;
}

/** Common aspect ratios at about one megapixel, multiples of 16. */
export const sizePresets: SizePreset[] = [
  { id: "1:1", label: "Square", width: 1024, height: 1024 },
  { id: "4:3", label: "Landscape", width: 1152, height: 864 },
  { id: "3:4", label: "Portrait", width: 864, height: 1152 },
  { id: "16:9", label: "Wide", width: 1344, height: 768 },
  { id: "9:16", label: "Tall", width: 768, height: 1344 },
];

export function presetFor(width: number, height: number): SizePreset | null {
  return (
    sizePresets.find((p) => p.width === width && p.height === height) ?? null
  );
}

const time = (job: ImageJob) => Date.parse(job.created_at);

export const isRunning = (job: ImageJob) =>
  job.status === "pending" || job.status === "generating";

export type GalleryItem =
  | { kind: "image"; key: string; job: ImageJob; index: number }
  | { kind: "pending"; key: string; job: ImageJob; slot: number }
  | { kind: "error"; key: string; job: ImageJob };

export interface GalleryDay {
  day: string;
  title: string;
  items: GalleryItem[];
}

/**
 * Jobs as gallery tiles, newest first and grouped by local day. A running job
 * takes one placeholder per expected image, so finished images replace their
 * placeholders in place. `hidden` skips images waiting to be deleted.
 */
export function galleryDays(
  jobs: ImageJob[],
  hidden: (job: string, index: number) => boolean = () => false,
  today: string = localDay(),
): GalleryDay[] {
  const days: GalleryDay[] = [];
  const sorted = [...jobs].sort((a, b) => time(b) - time(a));
  for (const job of sorted) {
    const items: GalleryItem[] = [];
    if (isRunning(job)) {
      for (let slot = 0; slot < Math.max(job.count, 1); slot++)
        items.push({ kind: "pending", key: `${job.id}:p${slot}`, job, slot });
    } else if (job.status === "error") {
      items.push({ kind: "error", key: `${job.id}:e`, job });
    } else {
      for (let index = 0; index < job.image_count; index++)
        if (!hidden(job.id, index))
          items.push({ kind: "image", key: `${job.id}:${index}`, job, index });
    }
    if (items.length === 0) continue;
    const day = localDay(new Date(job.created_at));
    const last = days.at(-1);
    if (last?.day === day) last.items.push(...items);
    else days.push({ day, title: dayHeading(day, today), items });
  }
  return days;
}

/** Number of queued jobs submitted before `job` that still wait to run. */
export function jobsAhead(jobs: ImageJob[], job: ImageJob): number {
  return jobs.filter((j) => isRunning(j) && time(j) < time(job)).length;
}

/** "0:07", "1:32" since `iso`. */
export function elapsed(iso: string, now: number = Date.now()): string {
  const s = Math.max(0, Math.floor((now - Date.parse(iso)) / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}
