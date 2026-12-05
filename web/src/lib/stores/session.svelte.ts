import { setUnauthorizedHandler } from "#lib/api/client.ts";

// Session state of the web app against the gateway, as seen through the
// reverse proxy. A signed-out proxy either redirects API calls to the identity
// provider (forward auth) or answers 401; both mean "sign in again".

export type SessionStatus = "checking" | "ok" | "signed-out" | "unreachable";

const SIGNIN_URL = "/api/session/signin";
const AUTO_SIGNIN_KEY = "localagent-auto-signin";

const channel =
  typeof BroadcastChannel !== "undefined"
    ? new BroadcastChannel("localagent-session")
    : null;

async function probe(): Promise<SessionStatus> {
  if (import.meta.env.DEV) return "ok";
  try {
    const res = await fetch("/api/session", {
      redirect: "manual",
      cache: "no-store",
      signal: AbortSignal.timeout(8000),
    });
    if (res.type === "opaqueredirect" || res.status === 401)
      return "signed-out";
    return res.ok ? "ok" : "unreachable";
  } catch {
    return "unreachable";
  }
}

function standalone(): boolean {
  return (
    window.matchMedia("(display-mode: standalone)").matches ||
    (navigator as Navigator & { standalone?: boolean }).standalone === true
  );
}

// In a browser tab, a top-level redirect through the identity provider is
// seamless while its own session is alive. Try it once per minute at most so a
// broken provider cannot cause a redirect loop.
function autoSignIn(): boolean {
  if (standalone()) return false;
  try {
    const last = Number(sessionStorage.getItem(AUTO_SIGNIN_KEY)) || 0;
    if (Date.now() - last < 60_000) return false;
    sessionStorage.setItem(AUTO_SIGNIN_KEY, String(Date.now()));
  } catch {
    return false;
  }
  window.location.replace(SIGNIN_URL);
  return true;
}

function createSession() {
  let status = $state<SessionStatus>("checking");

  // A failed re-check while the app is running keeps the current UI: only a
  // definite "signed out" replaces it.
  async function check() {
    const next = await probe();
    if (next === "signed-out" && autoSignIn()) return;
    if (status === "checking" || next !== "unreachable") status = next;
  }

  async function retry() {
    status = "checking";
    await check();
  }

  // In the home screen app, window.open keeps the identity provider inside the
  // app (same cookie jar) instead of handing it to an in-app Safari sheet that
  // cannot sign the app in. The sign-in endpoint is behind the proxy's auth, so
  // the provider runs first; the endpoint then broadcasts "signed-in" and
  // closes the window.
  function signIn() {
    const popup = window.open(SIGNIN_URL, "localagent-signin");
    if (!popup) window.location.href = SIGNIN_URL;
  }

  function start() {
    setUnauthorizedHandler(() => void check());
    check();
    const onVisible = () => {
      if (document.visibilityState === "visible") check();
    };
    const onMessage = () => check();
    document.addEventListener("visibilitychange", onVisible);
    channel?.addEventListener("message", onMessage);
    return () => {
      document.removeEventListener("visibilitychange", onVisible);
      channel?.removeEventListener("message", onMessage);
    };
  }

  return {
    get status() {
      return status;
    },
    start,
    retry,
    signIn,
  };
}

export const session = createSession();
