// The service worker keeps a known-good app shell so a launch never ends on a
// blank page, and receives push notifications.
export async function registerServiceWorker(): Promise<ServiceWorkerRegistration | null> {
  if (import.meta.env.DEV || !("serviceWorker" in navigator)) return null;
  try {
    await navigator.serviceWorker.register("/service-worker.js", {
      type: "module",
    });
    return await navigator.serviceWorker.ready;
  } catch {
    return null;
  }
}
