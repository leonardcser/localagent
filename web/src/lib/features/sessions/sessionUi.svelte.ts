import type { Session } from "#lib/api/types.ts";
import type { SessionOwner } from "#lib/stores/sessions.svelte.ts";

/** The session being edited, or a new one being logged after the fact. */
export type SessionDraft =
  | { kind: "edit"; session: Session }
  | { kind: "log"; owner: SessionOwner; startAt: number; endAt: number };

class SessionUi {
  draft = $state<SessionDraft | null>(null);

  edit(session: Session) {
    this.draft = { kind: "edit", session };
  }

  /** Logs time already spent: the last half hour unless a span is given. */
  log(owner: SessionOwner = {}, startAt?: number, endAt?: number) {
    const end = endAt ?? Math.floor(Date.now() / 60_000) * 60_000;
    this.draft = {
      kind: "log",
      owner,
      startAt: startAt ?? end - 30 * 60_000,
      endAt: end,
    };
  }

  close() {
    this.draft = null;
  }
}

export const sessionUi = new SessionUi();
