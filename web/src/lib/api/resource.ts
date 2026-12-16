import { request } from "./client.ts";

/** A patch as record fields: a cleared (`null`) field becomes absent. */
export function withoutNulls<T>(patch: object): Partial<T> {
  return Object.fromEntries(
    Object.entries(patch).map(([k, v]) => [k, v ?? undefined]),
  ) as Partial<T>;
}

const at = (base: string, id: string) => `${base}/${encodeURIComponent(id)}`;

/**
 * Create, update and delete of a record kind under `base`. Records are
 * created under the id the client picks; in an update `null` clears a field.
 */
export function resource<T, P extends object>(base: string) {
  return {
    create: (patch: P & { id: string }) => request<T>("POST", base, patch),
    get: (id: string) => request<T>("GET", at(base, id)),
    update: (id: string, patch: P) => request<T>("PUT", at(base, id), patch),
    /** `keepalive` lets the delete finish while the page is closing. */
    remove: (id: string, keepalive = false) =>
      request<T>("DELETE", at(base, id), undefined, { keepalive }),
  };
}
