import { redirect } from "@sveltejs/kit";

// Reminder notifications link here.
export function load({ url }) {
  redirect(307, `/today${url.search}`);
}
