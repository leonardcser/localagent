<script lang="ts">
import { decideCoding } from "#lib/api/chat.ts";
import { reportError } from "#lib/api/client.ts";
import type { CodingCard } from "#lib/api/events.ts";
import Button from "#lib/ui/Button.svelte";

let { id, content, permission }: CodingCard = $props();
let sent = $state(false);
async function decide(allow: boolean) {
  if (sent) return;
  sent = true;
  try {
    await decideCoding(id, allow);
  } catch (err) {
    sent = false;
    reportError(err, "Couldn't submit the coding decision");
  }
}
</script>

<article class="rounded-lg border border-border p-3.5">
  <h3 class="font-medium">{permission ? "smelt needs permission" : "Allow this coding action?"}</h3>
  <div class="mt-1 text-sm text-fg-subtle">{permission ? "Review the exact request before deciding" : "Expires after 90 seconds"}</div>
  <p class="my-3 max-h-[40dvh] overflow-y-auto whitespace-pre-wrap wrap-anywhere text-fg-muted">{content}</p>
  <div class="flex items-center justify-end gap-2">
    <Button disabled={sent} onclick={() => decide(false)}>{permission ? "Deny" : "Decline"}</Button>
    <Button disabled={sent} variant="primary" onclick={() => decide(true)}>Allow once</Button>
  </div>
</article>
