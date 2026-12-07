import { reportActive } from "#lib/api/chat.ts";
import { connectEvents, type LiveEvent } from "#lib/api/events.ts";
import { areas } from "./areas.svelte.ts";
import { blocks } from "./blocks.svelte.ts";
import { chat } from "./chat.svelte.ts";
import { links } from "./links.svelte.ts";
import { tasks } from "./tasks.svelte.ts";

/**
 * The app's single live connection, owned by the shell so every page gets
 * agent messages and task changes as they happen.
 */
class Live {
  online = $state(true);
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
      case "message":
        chat.receive(event);
        break;
      case "dismissed":
        chat.markDismissed([event.id]);
        break;
      case "activity":
        chat.receiveActivity(event.event);
        break;
      case "task":
        tasks.applyEvent(event.action, event.task);
        break;
      case "block":
        blocks.applyEvent(event.action, event.block);
        break;
      case "link":
        links.applyEvent(event.action, event.link);
        break;
      case "areas":
        areas.apply(event.areas);
        break;
    }
  }

  private reportVisibility = () => {
    if (!this.clientId) return;
    reportActive(this.clientId, document.visibilityState === "visible").catch(
      () => {},
    );
  };

  start(): () => void {
    const close = connectEvents({
      onEvent: (e) => this.dispatch(e),
      onOpen: (resumed) => {
        this.online = true;
        if (resumed) {
          chat.resync();
          tasks.load();
          areas.load();
          if (blocks.loaded) blocks.load();
          if (links.loaded) links.load();
        }
      },
      onDown: () => {
        this.online = false;
      },
    });
    document.addEventListener("visibilitychange", this.reportVisibility);
    return () => {
      close();
      document.removeEventListener("visibilitychange", this.reportVisibility);
    };
  }
}

export const live = new Live();
