import { reportError } from "#lib/api/client.ts";
import { subscribePush, vapidPublicKey } from "#lib/api/push.ts";
import { registerServiceWorker } from "#lib/serviceWorker.ts";
import { toasts } from "#lib/ui/toast.svelte.ts";

function urlBase64ToBytes(base64: string): Uint8Array<ArrayBuffer> {
  const padded = (base64 + "=".repeat((4 - (base64.length % 4)) % 4))
    .replace(/-/g, "+")
    .replace(/_/g, "/");
  const raw = atob(padded);
  const bytes = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i++) bytes[i] = raw.charCodeAt(i);
  return bytes;
}

/** Web push for agent messages and task reminders. */
class Push {
  readonly supported =
    typeof window !== "undefined" &&
    "serviceWorker" in navigator &&
    "PushManager" in window &&
    "Notification" in window;

  permission = $state<NotificationPermission>(
    typeof Notification !== "undefined" ? Notification.permission : "default",
  );

  async enable() {
    if (!this.supported) return;
    if (Notification.permission === "denied") {
      toasts.error("Notifications are blocked", {
        detail: "Allow them in the browser or system settings.",
      });
      return;
    }
    try {
      this.permission = await Notification.requestPermission();
      if (this.permission !== "granted") return;
      const reg = await registerServiceWorker();
      if (!reg) throw new Error("Service worker unavailable");
      const key = await vapidPublicKey();
      const sub = await reg.pushManager.subscribe({
        userVisibleOnly: true,
        applicationServerKey: urlBase64ToBytes(key),
      });
      await subscribePush(sub);
      toasts.show("Notifications are on");
    } catch (err) {
      reportError(err, "Couldn't enable notifications");
    }
  }
}

export const push = new Push();
