import { ApiError, reportError } from "#lib/api/client.ts";
import { undoable } from "./undo.ts";

/**
 * The records of a store that are deleted locally. They stay hidden while
 * their Undo toast shows and until the server has deleted them.
 */
export class Removals {
  private ids = $state(new Set<string>());

  has(id: string): boolean {
    return this.ids.has(id);
  }

  hide(ids: string[]) {
    this.ids = new Set([...this.ids, ...ids]);
  }

  show(ids: string[]) {
    this.ids = new Set([...this.ids].filter((id) => !ids.includes(id)));
  }

  /** Hides records at once and deletes them unless Undo is used. */
  remove(
    ids: string[],
    {
      message,
      detail,
      failed,
      ready,
      send,
      drop,
    }: {
      /** The toast's text. */
      message: string;
      detail?: string;
      /** The error toast's text. */
      failed: string;
      /** Resolves false when the records never reached the server. */
      ready?: () => Promise<boolean>;
      send: (keepalive: boolean) => Promise<unknown>;
      /** Forgets the records once they are gone. */
      drop: () => void;
    },
  ) {
    const show = () => this.show(ids);
    this.hide(ids);
    undoable(
      message,
      async (keepalive) => {
        try {
          if (!ready || (await ready())) await send(keepalive);
        } catch (err) {
          if (!(err instanceof ApiError && err.status === 404)) {
            reportError(err, failed);
            throw err;
          }
        }
        drop();
        show();
      },
      show,
      detail,
    );
  }
}
