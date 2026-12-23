import { reportActive } from "#lib/api/chat.ts";
import {
  connectEvents,
  type CodingCard,
  type LiveEvent,
} from "#lib/api/events.ts";
import { calendars } from "./calendars.svelte.ts";
import { chat } from "./chat.svelte.ts";
import { clock } from "./clock.svelte.ts";
import { entries } from "./entries.svelte.ts";
import { goals } from "./goals.svelte.ts";
import { habits } from "./habits.svelte.ts";
import { links } from "./links.svelte.ts";
import { notes } from "./notes.svelte.ts";
import { projects } from "./projects.svelte.ts";
import { sessions } from "./sessions.svelte.ts";
import { tags } from "./tags.svelte.ts";
import { tasks } from "./tasks.svelte.ts";

/**
 * The app's single live connection, owned by the shell so every page gets
 * agent messages and task changes as they happen.
 */
class Live {
  online = $state(true);
  confirmations = $state.raw<CodingCard[]>([]);
  private clientId: string | null = null;

  private dispatch(event: LiveEvent) {
    switch (event.type) {
      case "status":
        chat.processing = event.processing;
        if (event.client_id) {
          this.clientId = event.client_id;
          this.reportVisibility();
        }
        break;
      case "confirmations":
        this.confirmations = event.pending;
        break;
      case "message":
        chat.receive(event);
        break;
      case "dismissed":
        chat.markDismissed([event.id]);
        break;
      case "retracted":
        chat.retract(event.id);
        break;
      case "activity":
        chat.receiveActivity(event.event);
        break;
      case "task":
        tasks.applyEvent(event.action, event.task);
        sessions.invalidate();
        break;
      case "tag":
        tags.applyEvent(event.action, event.tag);
        break;
      case "link":
        links.applyEvent(event.action, event.link);
        break;
      case "entry":
        entries.applyEvent(event.action, event.entry);
        break;
      case "entries":
        void entries.refresh();
        break;
      case "goal":
        goals.applyEvent(event.action, event.goal);
        sessions.invalidate();
        break;
      case "project":
        projects.applyEvent(event.action, event.project);
        break;
      case "note":
        notes.applyEvent(event.action, event.note);
        break;
      case "session":
        sessions.applyEvent(event.action, event.session);
        break;
      case "focusTarget":
        tasks.focusTarget = event.focusTarget;
        break;
      case "dayEnd":
        clock.apply(event.dayEnd);
        break;
      case "calendar":
        calendars.applyEvent(event.action, event.calendar);
        void entries.refresh();
        break;
      case "account":
        calendars.applyAccount(event.action, event.account);
        break;
      case "calendars":
        void calendars.refresh();
        void entries.refresh();
        break;
      case "habits":
        habits.refresh();
        sessions.invalidate();
        break;
    }
  }

  private reportVisibility = () => {
    if (!this.clientId) return;
    reportActive(this.clientId, document.visibilityState === "visible").catch(
      () => {},
    );
  };

  // Load shell data and catch up any pages used before a disconnect.
  private sync() {
    void clock.load();
    if (tags.loaded) tags.refresh();
    else tags.load();
    if (calendars.loaded) calendars.refresh();
    else calendars.load();
    if (tasks.loaded) tasks.refresh();
    else tasks.load();
    if (chat.loaded) chat.refresh();
    else chat.load();
    if (habits.loaded) habits.refresh();
    else void habits.load();
    if (goals.loaded) goals.refresh();
    else void goals.load();
    if (projects.loaded) projects.refresh();
    else void projects.load();
    if (notes.loaded) notes.refresh();
    else void notes.load();
    // The running session shows everywhere.
    const today = new Date();
    today.setHours(0, 0, 0, 0);
    if (sessions.loaded) void sessions.refresh();
    else void sessions.cover(today.getTime(), today.getTime() + 86_400_000);
    if (entries.loaded) entries.refresh();
    if (links.loaded) links.refresh();
  }

  /**
   * Opens the connection and loads shell data. After a reconnect, `resumed`
   * runs first: the gateway may have restarted with a new build, and catching
   * up is skipped when it answers false.
   */
  start(resumed: () => Promise<boolean>): () => void {
    this.sync();
    const close = connectEvents({
      onEvent: (e) => this.dispatch(e),
      onOpen: (reconnected) => {
        this.online = true;
        if (reconnected)
          void resumed().then((catchUp) => {
            if (catchUp) this.sync();
          });
      },
      onDown: () => {
        this.online = false;
        this.confirmations = [];
      },
    });
    document.addEventListener("visibilitychange", this.reportVisibility);
    return () => {
      close();
      this.confirmations = [];
      document.removeEventListener("visibilitychange", this.reportVisibility);
    };
  }
}

export const live = new Live();
