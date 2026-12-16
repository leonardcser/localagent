import { request } from "./client.ts";
import { resource } from "./resource.ts";
import type { Entry, EntryPatch, Occurrence, Override } from "./types.ts";

export const entryApi = resource<Entry, EntryPatch>("/api/entries");

export interface EntryFilter {
  /** [start, end) in ms. */
  start?: number;
  end?: number;
  taskId?: string;
  habitId?: string;
  calendarId?: string;
}

/**
 * Entries of visible calendars with their occurrences in the range, or all
 * entries of one task, habit or calendar.
 */
export function listEntries(filter: EntryFilter) {
  const query = new URLSearchParams();
  for (const [k, v] of Object.entries(filter))
    if (v !== undefined) query.set(k, String(v));
  return request<{ entries: Entry[]; occurrences: Occurrence[] }>(
    "GET",
    `/api/entries?${query}`,
  );
}

const occurrence = (id: string, recurrenceId: string) =>
  `/api/entries/${encodeURIComponent(id)}/occurrences/${encodeURIComponent(recurrenceId)}`;

/** Moves, changes or cancels one occurrence of a series. */
export function changeOccurrence(
  id: string,
  change: Omit<Override, "recurrenceId">,
  recurrenceId: string,
) {
  return request<Entry>("PUT", occurrence(id, recurrenceId), change);
}

/** Puts one occurrence back as the series has it. */
export function restoreOccurrence(id: string, recurrenceId: string) {
  return request<Entry>("DELETE", occurrence(id, recurrenceId));
}
