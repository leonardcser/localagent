import { toasts } from "#lib/ui/toast.svelte.ts";

/** A failed API call. `status` is 0 when the server could not be reached. */
export class ApiError extends Error {
  constructor(
    readonly status: number,
    message: string,
  ) {
    super(message);
    this.name = "ApiError";
  }
}

let onUnauthorized: () => void = () => {};

/** The session store registers how to react to an expired sign-in. */
export function setUnauthorizedHandler(fn: () => void) {
  onUnauthorized = fn;
}

type Body = FormData | object | undefined;

const reads = new Set<Promise<unknown>>();

/** Resolves once no read is in flight, including reads started meanwhile. */
export async function readsSettled(): Promise<void> {
  while (reads.size) await Promise.allSettled(reads);
}

/**
 * Calls the gateway API and returns the parsed JSON body (undefined for 204).
 * Throws ApiError with the server's `{error}` message on any failure.
 */
export function request<T = void>(
  method: "GET" | "POST" | "PUT" | "DELETE",
  path: string,
  body?: Body,
  init: RequestInit = {},
): Promise<T> {
  const call = send<T>(method, path, body, init);
  if (method === "GET") {
    reads.add(call);
    const done = () => reads.delete(call);
    call.then(done, done);
  }
  return call;
}

async function send<T>(
  method: "GET" | "POST" | "PUT" | "DELETE",
  path: string,
  body: Body,
  init: RequestInit,
): Promise<T> {
  // Changes take the browser's zone, so a timed entry keeps its wall time.
  const headers: Record<string, string> = {
    "X-Timezone": Intl.DateTimeFormat().resolvedOptions().timeZone,
  };
  let payload: BodyInit | undefined;
  if (body instanceof FormData) payload = body;
  else if (body !== undefined) {
    headers["Content-Type"] = "application/json";
    payload = JSON.stringify(body);
  }

  let res: Response;
  try {
    res = await fetch(path, {
      method,
      headers,
      body: payload,
      redirect: "manual",
      ...init,
    });
  } catch (err) {
    if (err instanceof DOMException && err.name === "AbortError") throw err;
    throw new ApiError(0, "Can't reach localagent. Check the connection.");
  }

  // Forward auth answers an expired session with a redirect to the IdP.
  if (res.type === "opaqueredirect" || res.status === 401) {
    onUnauthorized();
    throw new ApiError(401, "Your session has expired.");
  }
  if (!res.ok) {
    let message = `${res.status} ${res.statusText}`.trim();
    try {
      const data = await res.json();
      if (typeof data?.error === "string") message = data.error;
    } catch {
      // Not JSON: keep the status line.
    }
    throw new ApiError(res.status, message);
  }
  if (res.status === 204 || res.headers.get("Content-Length") === "0")
    return undefined as T;
  const text = await res.text();
  return (text ? JSON.parse(text) : undefined) as T;
}

/** Shows a failed call as an error toast, with an optional retry action. */
export function reportError(err: unknown, action: string, retry?: () => void) {
  if (err instanceof DOMException && err.name === "AbortError") return;
  const reason = err instanceof Error ? err.message : String(err);
  toasts.error(`${action}: ${reason}`, retry);
}
