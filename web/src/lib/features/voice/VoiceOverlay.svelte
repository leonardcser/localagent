<script lang="ts">
import Ban from "@lucide/svelte/icons/ban";
import Check from "@lucide/svelte/icons/check";
import CircleAlert from "@lucide/svelte/icons/circle-alert";
import Clock from "@lucide/svelte/icons/clock";
import Mic from "@lucide/svelte/icons/mic";
import MicOff from "@lucide/svelte/icons/mic-off";
import Phone from "@lucide/svelte/icons/phone";
import X from "@lucide/svelte/icons/x";
import { onMount } from "svelte";
import CodingDecision from "#lib/features/agent/CodingDecision.svelte";
import ShownItems from "#lib/features/agent/ShownItems.svelte";
import { live } from "#lib/stores/live.svelte.ts";
import Spinner from "#lib/ui/Spinner.svelte";
import { type VoiceRequest, voice } from "./voice.svelte.ts";

const LABELS: Record<VoiceRequest["state"], string> = {
  queued: "Waiting",
  working: "Working",
  done: "Done",
  failed: "Failed",
  stopped: "Stopped",
};

let overlayEl = $state<HTMLElement>();
let captionsEl = $state<HTMLElement>();

const status = $derived(
  voice.state === "connecting"
    ? "Connecting"
    : voice.state === "starting"
      ? "Starting"
      : voice.state === "live"
        ? voice.muted
          ? "Muted"
          : "Live"
        : "Call ended",
);

$effect(() => {
  // Keep the newest caption in view as text streams in.
  void voice.captions.at(-1)?.text;
  captionsEl?.scrollTo({ top: captionsEl.scrollHeight });
});

onMount(() => {
  const onKey = (e: KeyboardEvent) => {
    // Escape closes a menu or dialog opened over the call, not the call.
    const layer = (e.target as Element).closest?.(
      "[role=menu],[role=dialog],[data-popover-content]",
    );
    if (e.key === "Escape" && (!layer || layer === overlayEl)) voice.stop();
  };
  window.addEventListener("keydown", onKey);
  return () => {
    window.removeEventListener("keydown", onKey);
    voice.stop();
  };
});
</script>

<div class="voice" bind:this={overlayEl} role="dialog" aria-modal="true" aria-label="Voice call">
  <header>
    <span class="status" class:waiting={voice.state === "connecting" || voice.state === "starting"} aria-live="polite">{status}</span>
    <span class="who" class:on={voice.userSpeaking}>You</span>
    <span class="who" class:on={voice.assistantSpeaking}>Assistant</span>
  </header>

  {#if live.confirmations.length || voice.shown}
    <div class="shown space-y-3">
      {#each live.confirmations as card (card.id)}
        <CodingDecision {...card} />
      {/each}
      {#if voice.shown}<ShownItems view={voice.shown} />{/if}
    </div>
  {/if}

  <div class="captions" bind:this={captionsEl} aria-live="polite">
    {#each voice.captions as c (c.id)}
      <p class={c.role}>{c.text}</p>
    {:else}
      {#if voice.state === "live"}<p class="hint">Say something</p>
      {:else if voice.state === "starting"}<p class="hint">Getting the call ready</p>{/if}
    {/each}
  </div>

  {#if voice.error}
    <p class="error">{voice.error}</p>
  {/if}
  {#if voice.requests.length}
    <ul class="requests" aria-label="Requests">
      {#each voice.requests.slice(-3) as r (r.id)}
        <li class={r.state}>
          <span class="state" role="img" aria-label={LABELS[r.state]}>
            {#if r.state === "working"}<Spinner />
            {:else if r.state === "done"}<Check />
            {:else if r.state === "failed"}<CircleAlert />
            {:else if r.state === "stopped"}<Ban />
            {:else}<Clock />{/if}
          </span>
          <span class="request">{r.text}</span>
        </li>
      {/each}
    </ul>
  {/if}

  <footer>
    {#if voice.state === "ended"}
      <button type="button" onclick={() => voice.stop()}>
        <span class="key"><X /></span>Close
      </button>
    {:else}
      <button type="button" aria-pressed={voice.muted} disabled={voice.state !== "live"} onclick={() => voice.toggleMute()}>
        <span class="key">{#if voice.muted}<MicOff />{:else}<Mic />{/if}</span>Mute
      </button>
      <button type="button" class="end" onclick={() => voice.stop()}>
        <span class="key"><Phone /></span>End
      </button>
    {/if}
  </footer>
</div>

<style>
  .voice {
    --fg: var(--color-fg);
    --muted: var(--color-fg-muted);
    --line: var(--color-border);
    position: fixed;
    inset: 0;
    /* Over the app, under the menus and dialogs its shown rows open. */
    z-index: 45;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: max(16px, env(safe-area-inset-top)) 20px max(16px, env(safe-area-inset-bottom));
    background: var(--color-bg);
    color: var(--fg);
  }
  header {
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: 13px;
    color: var(--muted);
  }
  .status {
    margin-right: auto;
    color: var(--fg);
    font-weight: 500;
  }
  .who::before {
    content: "";
    display: inline-block;
    width: 8px;
    height: 8px;
    margin-right: 6px;
    border-radius: 50%;
    background: var(--line);
    transition: background 120ms;
  }
  .who.on::before {
    background: var(--color-accent);
  }
  .captions {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
    width: 100%;
    max-width: 640px;
    margin: 0 auto;
    padding-top: 20vh;
    font-size: 18px;
    line-height: 1.45;
  }
  .shown {
    flex: 1 1 auto;
    min-height: 0;
    overflow-y: auto;
    width: 100%;
    max-width: 640px;
    margin: 0 auto;
    padding-top: 8px;
  }
  /* Every shown item may be gone: then the captions take the space back. */
  .shown:empty {
    display: none;
  }
  .shown:not(:empty) + .captions {
    flex: 0 1 auto;
    max-height: 30vh;
    padding-top: 0;
    font-size: 16px;
  }
  .captions p {
    margin: 0;
  }
  .user {
    color: var(--muted);
    text-align: right;
  }
  .hint {
    color: var(--muted);
    text-align: center;
  }
  .error {
    margin: 0;
    text-align: center;
    font-size: 14px;
    color: var(--color-danger);
  }
  .requests {
    display: flex;
    flex-direction: column;
    gap: 6px;
    width: 100%;
    max-width: 640px;
    margin: 0 auto;
    font-size: 14px;
    color: var(--muted);
  }
  .requests li {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .requests .working {
    color: var(--fg);
  }
  .failed .state {
    color: var(--color-danger);
  }
  .state {
    display: grid;
    flex: none;
  }
  .state :global(svg) {
    width: 16px;
    height: 16px;
  }
  .request {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .status.waiting {
    animation: pulse 1.4s ease-in-out infinite;
  }
  footer {
    display: flex;
    justify-content: center;
    gap: 56px;
    padding-block: 12px 20px;
  }
  button {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    color: var(--muted);
    font-size: 13px;
    -webkit-tap-highlight-color: transparent;
  }
  button:disabled {
    opacity: 0.4;
  }
  button:focus-visible {
    outline: none;
  }
  button:focus-visible .key {
    outline: 2px solid var(--color-accent);
    outline-offset: 3px;
  }
  .key {
    display: grid;
    place-items: center;
    width: 72px;
    height: 72px;
    border-radius: 50%;
    background: var(--color-fill-strong);
    color: var(--fg);
    transition:
      background 120ms,
      color 120ms,
      filter 120ms;
  }
  .key :global(svg) {
    width: 28px;
    height: 28px;
  }
  button:active .key {
    filter: brightness(0.8);
  }
  button[aria-pressed="true"] .key {
    background: var(--fg);
    color: var(--color-bg);
  }
  .end .key {
    background: oklch(0.62 0.23 27);
    color: white;
  }
  /* The handset lying down: hanging up. */
  .end .key :global(svg) {
    width: 32px;
    height: 32px;
    fill: currentColor;
    stroke: none;
    transform: rotate(135deg);
  }
  @keyframes pulse {
    50% {
      opacity: 0.45;
    }
  }
</style>
