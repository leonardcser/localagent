import type { Calendar } from "#lib/api/types.ts";
import { clockTime, localDay } from "#lib/domain/dates.ts";

/** When a remote calendar's events last arrived, or why they didn't. */
export function syncStatus(c: Calendar, now = Date.now()): string {
  if (c.syncError) return `Sync failed: ${c.syncError}`;
  if (!c.syncedAt) return "Not synced yet";
  const minutes = Math.floor((now - c.syncedAt) / 60_000);
  if (minutes < 1) return "Synced just now";
  if (minutes < 60) return `Synced ${minutes} min ago`;
  const at = new Date(c.syncedAt);
  if (localDay(at) === localDay(new Date(now)))
    return `Synced at ${clockTime(at)}`;
  return `Synced ${at.toLocaleDateString("en-GB", { day: "numeric", month: "short" })}`;
}

/** The host of a feed or server URL, for a short label. */
export function hostOf(url: string | undefined): string {
  if (!url) return "";
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}
