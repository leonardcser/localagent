<script lang="ts">
import { session } from "#lib/stores/session.svelte.ts";
import Button from "#lib/ui/Button.svelte";

let signedOut = $derived(session.status === "signed-out");
</script>

<div class="fixed inset-0 flex flex-col items-center justify-center gap-2 px-6 pt-safe pb-safe text-center">
  <img src="/icon.svg" alt="" class="mb-3 size-14 rounded-xl" />
  <h1 class="text-lg font-semibold">
    {signedOut ? "Sign in to localagent" : "Can't reach localagent"}
  </h1>
  <p class="max-w-72 text-base text-fg-muted">
    {signedOut
      ? "Your session has expired."
      : "Check that you are on the home network or VPN, then try again."}
  </p>
  <Button variant="primary" size="lg" class="mt-4" onclick={() => (signedOut ? session.signIn() : session.retry())}>
    {signedOut ? "Sign in" : "Try again"}
  </Button>
</div>
