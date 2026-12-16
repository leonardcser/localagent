import * as manifest from "$app/manifest";
import { self } from "$app/service-worker";

const build = manifest.immutable.map((f) => f.path);

// The app shell (index.html) is served network-first. A copy is kept only once
// every asset it references is cached, so the fallback can always boot. The
// fallback is used when the network fails or when the proxy answers a launch
// with a sign-in redirect: the app then starts and shows its own sign-in screen
// instead of leaving the home screen app for the identity provider.
const SHELL_CACHE = "shell";
const ASSET_CACHE = "assets";
const SHELL_URL = "/";

function shellRefs(html: string): string[] {
  return [...new Set(html.match(/\/_app\/immutable\/[^"'\s)]+/g) ?? [])];
}

async function cacheAsset(cache: Cache, url: string): Promise<void> {
  if (await cache.match(url)) return;
  const res = await fetch(url);
  if (!res.ok || res.type !== "basic")
    throw new Error(`fetch ${url}: ${res.status}`);
  await cache.put(url, res);
}

async function storeShell(res: Response): Promise<void> {
  if (
    res.type !== "basic" ||
    !res.headers.get("content-type")?.includes("text/html")
  )
    return;
  const html = await res.text();
  const assets = await caches.open(ASSET_CACHE);
  await Promise.all(shellRefs(html).map((url) => cacheAsset(assets, url)));
  const shell = await caches.open(SHELL_CACHE);
  await shell.put(
    SHELL_URL,
    new Response(html, {
      headers: { "Content-Type": "text/html; charset=utf-8" },
    }),
  );
}

async function cachedShell(): Promise<Response | undefined> {
  return caches.match(SHELL_URL, { cacheName: SHELL_CACHE });
}

// Best effort: cache the whole build so lazily loaded routes work from the
// fallback shell too.
async function warmBuild(): Promise<void> {
  const assets = await caches.open(ASSET_CACHE);
  const queue = [...build];
  const worker = async () => {
    for (let url = queue.shift(); url; url = queue.shift()) {
      await cacheAsset(assets, url).catch(() => {});
    }
  };
  await Promise.all(Array.from({ length: 6 }, worker));
}

// Keep this build and whatever the cached shell references, drop the rest.
async function pruneAssets(): Promise<void> {
  const keep = new Set(build);
  const shell = await cachedShell();
  if (shell) for (const url of shellRefs(await shell.text())) keep.add(url);
  const assets = await caches.open(ASSET_CACHE);
  for (const req of await assets.keys()) {
    if (!keep.has(new URL(req.url).pathname)) await assets.delete(req);
  }
}

self.addEventListener("install", (event) => {
  event.waitUntil(
    fetch(SHELL_URL, { cache: "no-store", redirect: "manual" })
      .then((res) => (res.ok ? storeShell(res) : undefined))
      .catch(() => {})
      .then(warmBuild)
      .then(() => self.skipWaiting()),
  );
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) =>
        Promise.all(
          keys
            .filter((k) => k !== SHELL_CACHE && k !== ASSET_CACHE)
            .map((k) => caches.delete(k)),
        ),
      )
      .then(pruneAssets)
      .then(() => self.clients.claim()),
  );
});

async function navigate(event: FetchEvent): Promise<Response> {
  let res: Response | undefined;
  try {
    // Always revalidate the shell: a cached one boots the previous build.
    res = await fetch(event.request, { cache: "no-cache" });
  } catch {
    res = undefined;
  }
  if (res?.ok) {
    event.waitUntil(storeShell(res.clone()).catch(() => {}));
    return res;
  }
  const signInRedirect = res?.type === "opaqueredirect" || res?.status === 401;
  if (!res || signInRedirect) {
    const shell = await cachedShell();
    if (shell) return shell;
  }
  return res ?? Response.error();
}

async function immutable(req: Request): Promise<Response> {
  const cache = await caches.open(ASSET_CACHE);
  const hit = await cache.match(req);
  if (hit) return hit;
  const res = await fetch(req);
  if (res.ok && res.type === "basic") await cache.put(req, res.clone());
  return res;
}

self.addEventListener("fetch", (event) => {
  const req = event.request;
  if (req.method !== "GET") return;
  const url = new URL(req.url);
  if (url.origin !== self.location.origin) return;
  if (req.mode === "navigate") {
    // API and proxy endpoints (sign-in, auth callback) always hit the network.
    if (
      url.pathname.startsWith("/api/") ||
      url.pathname.startsWith("/outpost.goauthentik.io/")
    ) {
      return;
    }
    event.respondWith(navigate(event));
  } else if (url.pathname.startsWith("/_app/immutable/")) {
    event.respondWith(immutable(req));
  }
});

// --- Push notifications ---
self.addEventListener("push", (event: PushEvent) => {
  if (!event.data) return;

  const data = event.data.json() as {
    type?: string;
    title?: string;
    body?: string;
    url?: string;
    taskId?: string;
  };
  const type = data.type || "chat";
  const title = data.title || "localagent";
  const body = data.body || "";
  const url = data.url || "/";

  if (type === "reminder") {
    event.waitUntil(
      self.registration.showNotification(title, {
        body,
        tag: `reminder-${data.taskId ?? "unknown"}`,
        requireInteraction: true,
        data: { url },
      }),
    );
    return;
  }

  event.waitUntil(
    self.clients
      .matchAll({ type: "window", includeUncontrolled: true })
      .then((windowClients) => {
        const chatActive = windowClients.some((c) => {
          const wc = c as WindowClient;
          const onChat = new URL(wc.url).pathname === "/agent";
          return onChat && (wc.focused || wc.visibilityState === "visible");
        });
        if (chatActive) return;
        return self.registration.showNotification(title, {
          body,
          tag: "localagent-message",
          data: { url },
        });
      }),
  );
});

// --- Notification click ---
self.addEventListener("notificationclick", (event: NotificationEvent) => {
  event.notification.close();
  const url = (event.notification.data?.url as string) || "/";

  event.waitUntil(
    self.clients
      .matchAll({ type: "window", includeUncontrolled: true })
      .then((clients) => {
        for (const client of clients) {
          if (new URL(client.url).pathname === url && "focus" in client) {
            return (client as WindowClient).focus();
          }
        }
        return self.clients.openWindow(url);
      }),
  );
});
