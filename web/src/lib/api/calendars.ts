import { request } from "./client.ts";
import { resource } from "./resource.ts";
import type {
  Account,
  Calendar,
  CalendarPatch,
  RemoteCalendar,
} from "./types.ts";

export const calendarApi = resource<Calendar, CalendarPatch>("/api/calendars");

export function listCalendars() {
  return request<{ calendars: Calendar[]; accounts: Account[] }>(
    "GET",
    "/api/calendars",
  );
}

/** Refreshes a remote calendar now; a failure is kept in `syncError`. */
export function syncCalendar(id: string) {
  return request<Calendar>(
    "POST",
    `/api/calendars/${encodeURIComponent(id)}/sync`,
  );
}

/** Copies the events of iCalendar text into a local calendar. */
export function importIcs(id: string, ics: string) {
  return request<{ imported: number }>(
    "POST",
    `/api/calendars/${encodeURIComponent(id)}/import`,
    { ics },
  );
}

/** Signs in to a CalDAV server; the account is saved only if that works. */
export function connectAccount(input: {
  id: string;
  server?: string;
  username: string;
  password: string;
}) {
  return request<{ account: Account; calendars: RemoteCalendar[] }>(
    "POST",
    "/api/calendar-accounts",
    input,
  );
}

/** Removes an account with its calendars. */
export function disconnectAccount(id: string) {
  return request<Account>(
    "DELETE",
    `/api/calendar-accounts/${encodeURIComponent(id)}`,
  );
}

export async function remoteCalendars(id: string) {
  const res = await request<{ calendars: RemoteCalendar[] }>(
    "GET",
    `/api/calendar-accounts/${encodeURIComponent(id)}/calendars`,
  );
  return res.calendars;
}
