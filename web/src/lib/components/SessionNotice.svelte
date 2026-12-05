<script lang="ts">
import { session } from "#lib/stores/session.svelte.ts";

let signedOut = $derived(session.status === "signed-out");
</script>

<div
  class="pt-safe pb-safe fixed inset-0 flex flex-col items-center justify-center gap-3 px-6 text-center"
>
  <svg viewBox="0 0 512 512" class="mb-2 h-14 w-14" aria-hidden="true">
    <rect width="512" height="512" rx="112" class="fill-bg-tertiary" />
    <g
      fill="none"
      stroke-width="36"
      stroke-linecap="round"
      stroke-linejoin="round"
      class="stroke-text-primary"
    >
      <path d="M168 196l72 60-72 60" />
      <path d="M276 316h76" />
    </g>
  </svg>
  <h1 class="text-[15px] font-semibold text-text-primary">
    {signedOut ? "Sign in to localagent" : "Can't reach localagent"}
  </h1>
  <p class="max-w-[300px] text-[13px] leading-relaxed text-text-secondary">
    {signedOut
      ? "Your session has expired."
      : "Check that you are on the home network or VPN, then try again."}
  </p>
  <button
    class="mt-2 rounded-lg bg-text-primary px-4 py-2 text-[13px] font-medium text-bg transition-opacity hover:opacity-90"
    onclick={() => (signedOut ? session.signIn() : session.retry())}
  >
    {signedOut ? "Sign in" : "Try again"}
  </button>
</div>
