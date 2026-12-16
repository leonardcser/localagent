<script lang="ts">
import { onMount } from "svelte";
import { voice } from "./voice.svelte.ts";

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
    if (e.key === "Escape") voice.stop();
  };
  window.addEventListener("keydown", onKey);
  return () => {
    window.removeEventListener("keydown", onKey);
    voice.stop();
  };
});
</script>

<div class="voice" role="dialog" aria-modal="true" aria-label="Voice call">
  <header>
    <span class="status" class:waiting={voice.state === "connecting" || voice.state === "starting"} aria-live="polite">{status}</span>
    <span class="who" class:on={voice.userSpeaking}>You</span>
    <span class="who" class:on={voice.assistantSpeaking}>Assistant</span>
  </header>

  <div class="captions" bind:this={captionsEl} aria-live="polite">
    {#each voice.captions as c (c.id)}
      <p class={c.role} class:inject={c.inject}>{c.text}</p>
    {:else}
      {#if voice.state === "live"}<p class="hint">Say something</p>
      {:else if voice.state === "starting"}<p class="hint">This takes a few seconds</p>{/if}
    {/each}
  </div>

  {#if voice.error}
    <p class="error">{voice.error}</p>
  {/if}
  {#if voice.agentWorking}
    <p class="working">Working on it</p>
  {/if}

  <footer>
    {#if voice.state === "ended"}
      <button type="button" onclick={() => voice.stop()}>Close</button>
    {:else}
      <button type="button" aria-pressed={voice.muted} disabled={voice.state !== "live"} onclick={() => voice.toggleMute()}>
        {voice.muted ? "Unmute" : "Mute"}
      </button>
      <button type="button" class="end" onclick={() => voice.stop()}>End</button>
    {/if}
  </footer>
</div>

<style>
  .voice {
    --fg: var(--color-fg, var(--color-text-primary));
    --muted: var(--color-fg-muted, var(--color-text-muted));
    --line: var(--color-border, rgba(127, 127, 127, 0.25));
    position: fixed;
    inset: 0;
    z-index: 70;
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
  .captions p {
    margin: 0;
  }
  .user {
    color: var(--muted);
    text-align: right;
  }
  .inject {
    border-left: 2px solid var(--color-accent);
    padding-left: 10px;
  }
  .hint {
    color: var(--muted);
    text-align: center;
  }
  .error,
  .working {
    margin: 0;
    text-align: center;
    font-size: 14px;
  }
  .error {
    color: var(--color-danger, var(--color-error));
  }
  .working {
    color: var(--muted);
  }
  .working,
  .status.waiting {
    animation: pulse 1.4s ease-in-out infinite;
  }
  footer {
    display: flex;
    justify-content: center;
    gap: 12px;
  }
  button {
    min-width: 96px;
    height: 36px;
    padding: 0 16px;
    border: 1px solid var(--line);
    border-radius: 18px;
    background: transparent;
    color: var(--fg);
    font: inherit;
    font-size: 14px;
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  button[aria-pressed="true"] {
    background: var(--line);
  }
  .end {
    border-color: transparent;
    background: var(--color-danger, var(--color-error));
    color: white;
  }
  @keyframes pulse {
    50% {
      opacity: 0.45;
    }
  }
</style>
