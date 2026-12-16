/**
 * A new id in the server's format (16 lowercase hex characters). Items are
 * created under the id the client picks, so an optimistic copy keeps its
 * identity when the server confirms it.
 */
export function newId(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(8));
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

/**
 * Creates still on their way to the server. A change to an item that is
 * still being created waits for it, so the server never sees an edit, a
 * delete or a child before the item itself.
 */
export class Creates {
  private inFlight = new Map<string, Promise<boolean>>();

  /** Tracks the create of id; send resolves true once the item exists. */
  track(id: string, send: () => Promise<boolean>): Promise<boolean> {
    const done = send().finally(() => this.inFlight.delete(id));
    this.inFlight.set(id, done);
    return done;
  }

  /** Resolves true when id exists on the server, false if its create failed. */
  ready(id: string): Promise<boolean> {
    return this.inFlight.get(id) ?? Promise.resolve(true);
  }

  /** Resolves true when all ids exist on the server. */
  async allReady(ids: Iterable<string>): Promise<boolean> {
    const results = await Promise.all([...ids].map((id) => this.ready(id)));
    return results.every(Boolean);
  }
}
