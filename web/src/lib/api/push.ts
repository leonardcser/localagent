import { request } from "./client.ts";

export async function vapidPublicKey(): Promise<string> {
  const res = await request<{ key: string }>(
    "GET",
    "/api/push/vapid-public-key",
  );
  return res.key;
}

export function subscribePush(sub: PushSubscription): Promise<void> {
  return request("POST", "/api/push/subscribe", sub.toJSON());
}
