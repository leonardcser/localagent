import { reportError } from "#lib/api/client.ts";
import { withoutNulls } from "#lib/api/resource.ts";
import {
  listSessions,
  type SessionTotals,
  sessionApi,
  sessionTotals,
  startSession,
  stopSession,
} from "#lib/api/sessions.ts";
import type { Goal, Session, SessionPatch } from "#lib/api/types.ts";
import { atMinutes } from "#lib/domain/calendar.ts";
import { addDays } from "#lib/domain/dates.ts";
import { forGoal } from "#lib/domain/goals.ts";
import { projectOf } from "#lib/domain/projects.ts";
import {
  ownerOf,
  type SessionOwner,
  sameOwner,
  spent,
} from "#lib/domain/sessions.ts";
import { clock } from "./clock.svelte.ts";
import { habits } from "./habits.svelte.ts";
import { tasks } from "./tasks.svelte.ts";
import { Creates, newId } from "./creates.ts";
import { undoable } from "./undo.ts";

/** Sessions stopped sooner than this are dropped, with an Undo. */
const SHORTEST = 60_000;
const PAUSED_KEY = "session-paused";

/** The session paused today on this device, if any. */
function loadPaused(): SessionOwner | null {
  if (typeof localStorage === "undefined") return null;
  try {
    const { owner, day } = JSON.parse(localStorage.getItem(PAUSED_KEY) ?? "{}");
    return owner && day === clock.today ? owner : null;
  } catch {
    return null;
  }
}

/**
 * Work sessions over the window pages ask for, plus the running one, kept
 * live by the shell. Starting and stopping show at once.
 */
class Sessions {
  all = $state<Session[]>([]);
  loaded = $state(false);
  /** The current time while a session runs, ticking each second. */
  now = $state(Date.now());
  /** Time in finished sessions per task and goal, from the server. */
  totals = $state<SessionTotals>({ tasks: {}, goals: {}, projects: {} });
  private totalsTimer: ReturnType<typeof setTimeout> | undefined;
  private window: [number, number] | null = null;
  private fetching: Promise<void> | null = null;
  private stale = false;
  private timer: ReturnType<typeof setInterval> | undefined;
  private hidden = $state(new Set<string>());
  readonly creates = new Creates();
  /** What was paused today, to resume; remembered on this device. */
  paused = $state<SessionOwner | null>(loadPaused());

  list = $derived(this.all.filter((s) => !this.hidden.has(s.id)));
  /** The time: to the second while a session runs, else to the minute. */
  get time(): number {
    return this.running ? this.now : clock.now;
  }
  running = $derived(this.list.find((s) => !s.endAt));
  /** The running session, else what was paused. */
  current = $derived<SessionOwner | null>(this.running ?? this.paused);
  byId = $derived(new Map(this.list.map((s) => [s.id, s])));

  constructor() {
    $effect.root(() => {
      $effect(() => {
        clearInterval(this.timer);
        if (!this.running) return;
        this.now = Date.now();
        this.timer = setInterval(() => (this.now = Date.now()), 1000);
        return () => clearInterval(this.timer);
      });
    });
  }

  /** Loads [start, end) along with what is loaded already. */
  async cover(start: number, end: number): Promise<void> {
    const w = this.window;
    if (w && w[0] <= start && end <= w[1]) return this.fetching ?? undefined;
    this.window = w
      ? [Math.min(w[0], start), Math.max(w[1], end)]
      : [start, end];
    return this.refresh();
  }

  async refresh(): Promise<void> {
    this.invalidate();
    if (!this.window) return;
    if (this.fetching) {
      this.stale = true;
      return this.fetching;
    }
    this.fetching = (async () => {
      do {
        this.stale = false;
        const [start, end] = this.window as [number, number];
        try {
          this.all = await listSessions(start, end);
          this.loaded = true;
        } catch (err) {
          reportError(err, "Couldn't load sessions", () => this.refresh());
          return;
        }
      } while (this.stale);
    })().finally(() => (this.fetching = null));
    return this.fetching;
  }

  /** Reloads the totals soon: sessions, or what they count toward, changed. */
  invalidate() {
    clearTimeout(this.totalsTimer);
    this.totalsTimer = setTimeout(async () => {
      try {
        this.totals = await sessionTotals();
      } catch (err) {
        reportError(err, "Couldn't load time spent");
      }
    }, 300);
  }

  /** The running session's time inside `[from, to)` if `counts` it. */
  private live(counts: (s: Session) => boolean, from = 0, to = Infinity) {
    const r = this.running;
    if (!r || !counts(r)) return 0;
    return Math.max(0, Math.min(to, this.now) - Math.max(from, r.startAt));
  }

  /** Time spent on a task, the running session included. */
  taskSpent(id: string): number {
    return (this.totals.tasks[id] ?? 0) + this.live((s) => s.taskId === id);
  }

  /** Time spent toward a goal in its period, the running session included. */
  goalSpent(goal: Goal): number {
    return (
      (this.totals.goals[goal.id] ?? 0) +
      this.live(
        (s) => forGoal(goal.id, s, tasks.byId, habits.all),
        atMinutes(goal.startOn, 0),
        atMinutes(goal.endOn, 0),
      )
    );
  }

  /** Time spent on a project, on it or its tasks, the running session included. */
  projectSpent(id: string): number {
    return (
      (this.totals.projects[id] ?? 0) +
      this.live((s) => {
        const task = s.taskId ? tasks.byId.get(s.taskId) : undefined;
        return (
          s.projectId === id || (!!task && projectOf(task, tasks.byId) === id)
        );
      })
    );
  }

  private upsert(s: Session) {
    this.all = this.all.some((x) => x.id === s.id)
      ? this.all.map((x) => (x.id === s.id ? s : x))
      : [...this.all, s];
  }

  /** Whether the running session is for this task, habit, goal or project. */
  isRunning(owner: SessionOwner): boolean {
    const r = this.running;
    if (!r) return false;
    return (
      (!!owner.taskId && r.taskId === owner.taskId) ||
      (!!owner.habitId && r.habitId === owner.habitId) ||
      (!!owner.goalId && r.goalId === owner.goalId) ||
      (!!owner.projectId && r.projectId === owner.projectId)
    );
  }

  /** Time on `owner` today, the running session included. */
  today(owner: SessionOwner): number {
    const from = atMinutes(clock.today, 0);
    const to = atMinutes(addDays(clock.today, 1), 0);
    return spent(this.list, from, to, this.time, (s) => sameOwner(s, owner));
  }

  /** Starts a session now, stopping the running one. */
  async start(owner: SessionOwner) {
    this.setPaused(null);
    const before = this.all;
    const previous = this.running;
    const now = Date.now();
    const draft: Session = {
      ...withoutNulls<Session>(owner),
      id: newId(),
      startAt: now,
      createdAt: now,
      updatedAt: now,
    };
    this.all = [
      ...this.all.map((s) =>
        s.endAt ? s : { ...s, endAt: Math.max(now, s.startAt + 1000) },
      ),
      draft,
    ];
    try {
      this.upsert(await startSession({ ...owner, id: draft.id }));
    } catch (err) {
      this.all = before;
      reportError(err, "Couldn't start the session", () => this.start(owner));
      return;
    }
    if (previous) this.dropIfShort(previous.id);
  }

  async stop() {
    this.setPaused(null);
    await this.end();
  }

  /** Stops the running session and keeps what it was for, to resume. */
  async pause() {
    const running = this.running;
    if (running && (await this.end(false))) this.setPaused(ownerOf(running));
  }

  resume() {
    if (this.paused) void this.start(this.paused);
  }

  private setPaused(owner: SessionOwner | null) {
    this.paused = owner;
    if (owner)
      localStorage.setItem(
        PAUSED_KEY,
        JSON.stringify({ owner, day: clock.today }),
      );
    else localStorage.removeItem(PAUSED_KEY);
  }

  /**
   * Ends the running session; false if there was none or it failed. A short
   * one is dropped as a misclick, unless it is only paused.
   */
  private async end(dropShort = true): Promise<boolean> {
    const running = this.running;
    if (!running) return false;
    const before = this.all;
    this.upsert({
      ...running,
      endAt: Math.max(Date.now(), running.startAt + 1000),
    });
    try {
      const { session } = await stopSession();
      if (session) this.upsert(session);
    } catch (err) {
      this.all = before;
      reportError(err, "Couldn't stop the session", () => this.stop());
      return false;
    }
    if (dropShort) this.dropIfShort(running.id);
    return true;
  }

  /**
   * Drops a session stopped within a minute, most likely a misclick, unless
   * it continues time already spent on the same thing today.
   */
  private dropIfShort(id: string) {
    const s = this.byId.get(id);
    if (!s?.endAt) return;
    const length = s.endAt - s.startAt;
    if (length < SHORTEST && this.today(s) <= length)
      this.remove(id, "Session under a minute discarded");
  }

  /** Starts a session for `owner`, or stops it if it is the one running. */
  toggle(owner: SessionOwner) {
    return this.isRunning(owner) ? this.stop() : this.start(owner);
  }

  /** Records a session after the fact. */
  add(patch: SessionPatch & { startAt: number; endAt: number }): Session {
    const now = Date.now();
    const draft: Session = {
      ...withoutNulls<Session>(patch),
      startAt: patch.startAt,
      endAt: patch.endAt,
      id: newId(),
      createdAt: now,
      updatedAt: now,
    };
    this.upsert(draft);
    void this.creates.track(draft.id, async () => {
      try {
        this.upsert(await sessionApi.create({ ...patch, id: draft.id }));
        return true;
      } catch (err) {
        this.all = this.all.filter((s) => s.id !== draft.id);
        reportError(err, "Couldn't save the session", () => this.add(patch));
        return false;
      }
    });
    return draft;
  }

  async update(id: string, patch: SessionPatch) {
    const before = this.all.find((s) => s.id === id);
    if (!before) return;
    this.upsert({ ...before, ...withoutNulls<Session>(patch) });
    if (!(await this.creates.ready(id))) return;
    try {
      this.upsert(await sessionApi.update(id, patch));
    } catch (err) {
      this.upsert(before);
      reportError(err, "Couldn't save the session", () =>
        this.update(id, patch),
      );
    }
  }

  /** Hides the session at once; it is deleted unless Undo is used. */
  remove(id: string, message = "Session deleted") {
    this.setHidden(id, true);
    undoable(
      message,
      async () => {
        if (!(await this.creates.ready(id))) return;
        try {
          await sessionApi.remove(id);
        } catch (err) {
          reportError(err, "Couldn't delete the session");
          throw err;
        }
        this.all = this.all.filter((s) => s.id !== id);
        this.setHidden(id, false);
      },
      () => this.setHidden(id, false),
    );
  }

  private setHidden(id: string, on: boolean) {
    const next = new Set(this.hidden);
    if (on) next.add(id);
    else next.delete(id);
    this.hidden = next;
  }

  applyEvent(action: "created" | "updated" | "deleted", session: Session) {
    this.invalidate();
    if (action === "deleted")
      this.all = this.all.filter((s) => s.id !== session.id);
    else this.upsert(session);
  }
}

export const sessions = new Sessions();
