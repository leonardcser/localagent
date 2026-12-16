import {
  calendarApi,
  connectAccount,
  disconnectAccount,
  importIcs,
  listCalendars,
  remoteCalendars,
  syncCalendar,
} from "#lib/api/calendars.ts";
import { reportError } from "#lib/api/client.ts";
import type {
  Account,
  Calendar,
  CalendarPatch,
  RemoteCalendar,
} from "#lib/api/types.ts";
import { byRank, lastRank } from "#lib/domain/ordering.ts";
import { newId } from "./creates.ts";

/** Calendars and CalDAV accounts, kept live by the shell. */
class Calendars {
  all = $state<Calendar[]>([]);
  accounts = $state<Account[]>([]);
  loaded = $state(false);
  private loading: Promise<void> | null = null;

  byId = $derived(new Map(this.all.map((c) => [c.id, c])));
  list = $derived(this.all.toSorted(byRank));
  /** Calendars the app can add to and edit. */
  local = $derived(this.list.filter((c) => c.source === "local"));
  /** Where new entries go: the first local calendar. */
  defaultId = $derived(this.local[0]?.id ?? "");

  load(): Promise<void> {
    this.loading ??= this.refresh();
    return this.loading;
  }

  async refresh() {
    try {
      const res = await listCalendars();
      this.all = res.calendars;
      this.accounts = res.accounts;
      this.loaded = true;
    } catch (err) {
      this.loading = null;
      reportError(err, "Couldn't load calendars", () => this.load());
    }
  }

  editable(id: string): boolean {
    return this.byId.get(id)?.source === "local";
  }

  private upsert(c: Calendar) {
    this.all = this.all.some((x) => x.id === c.id)
      ? this.all.map((x) => (x.id === c.id ? c : x))
      : [...this.all, c];
  }

  /**
   * Adds a local calendar, an .ics feed (`url`) or a calendar of a CalDAV
   * account (`accountId` and `url`). Remote ones sync right away.
   */
  async add(input: {
    name: string;
    hue?: number;
    url?: string;
    accountId?: string;
  }): Promise<Calendar | null> {
    const source = input.accountId ? "caldav" : input.url ? "ics" : "local";
    try {
      const c = await calendarApi.create({
        ...input,
        id: newId(),
        source,
        rank: lastRank(this.all.map((c) => c.rank)),
      });
      this.upsert(c);
      if (source !== "local") void this.sync(c.id);
      return c;
    } catch (err) {
      reportError(err, "Couldn't add the calendar");
      return null;
    }
  }

  async update(id: string, patch: CalendarPatch): Promise<boolean> {
    const before = this.byId.get(id);
    if (!before) return false;
    this.upsert({ ...before, ...(patch as Partial<Calendar>) });
    try {
      this.upsert(await calendarApi.update(id, patch));
      return true;
    } catch (err) {
      this.upsert(before);
      reportError(err, "Couldn't change the calendar");
      return false;
    }
  }

  async remove(id: string): Promise<boolean> {
    try {
      await calendarApi.remove(id);
      this.all = this.all.filter((c) => c.id !== id);
      return true;
    } catch (err) {
      reportError(err, "Couldn't delete the calendar");
      return false;
    }
  }

  async sync(id: string): Promise<void> {
    try {
      this.upsert(await syncCalendar(id));
    } catch (err) {
      reportError(err, "Couldn't sync the calendar");
    }
  }

  /** Copies the events of an .ics file into a local calendar. */
  async import(id: string, ics: string): Promise<number | null> {
    try {
      return (await importIcs(id, ics)).imported;
    } catch (err) {
      reportError(err, "Couldn't import the file");
      return null;
    }
  }

  /** Signs in to a CalDAV account and lists its calendars; throws on failure. */
  async connect(input: {
    server?: string;
    username: string;
    password: string;
  }): Promise<{ account: Account; calendars: RemoteCalendar[] }> {
    const res = await connectAccount({ ...input, id: newId() });
    this.accounts = [
      ...this.accounts.filter((a) => a.id !== res.account.id),
      res.account,
    ];
    return res;
  }

  remoteCalendars(accountId: string): Promise<RemoteCalendar[]> {
    return remoteCalendars(accountId);
  }

  /** Removes an account and its calendars. */
  async disconnect(id: string): Promise<boolean> {
    try {
      await disconnectAccount(id);
      this.accounts = this.accounts.filter((a) => a.id !== id);
      this.all = this.all.filter((c) => c.accountId !== id);
      return true;
    } catch (err) {
      reportError(err, "Couldn't remove the account");
      return false;
    }
  }

  applyEvent(action: "created" | "updated" | "deleted", c: Calendar) {
    if (action === "deleted") this.all = this.all.filter((x) => x.id !== c.id);
    else this.upsert(c);
  }

  applyAccount(action: "created" | "updated" | "deleted", a: Account) {
    const rest = this.accounts.filter((x) => x.id !== a.id);
    this.accounts = action === "deleted" ? rest : [...rest, a];
  }
}

export const calendars = new Calendars();
