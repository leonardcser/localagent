<script lang="ts">
import Mic from "@lucide/svelte/icons/mic";
import X from "@lucide/svelte/icons/x";
import { onMount } from "svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import { voice } from "./voice.svelte.ts";

const labels = {
  idle: "",
  connecting: "Connecting",
  listening: "Listening",
  processing: "Thinking",
  speaking: "Speaking",
};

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

<div
  role="dialog"
  aria-modal="true"
  aria-label="Voice mode"
  class="fixed inset-0 z-[70] flex flex-col items-center justify-center bg-bg pt-safe pb-safe animate-[fade-in_200ms_var(--ease-out)]"
>
  <div class="absolute top-[max(1rem,env(safe-area-inset-top))] right-4">
    <IconButton icon={X} label="End voice mode" shortcut="esc" size="lg" variant="secondary" class="rounded-full" onclick={() => voice.stop()} />
  </div>

  <div class="flex w-full max-w-md flex-col items-center gap-6 px-8 text-center">
    <div class="orb relative flex size-32 items-center justify-center" data-state={voice.state}>
      <span class="ring"></span>
      <span class="ring [animation-delay:0.5s]"></span>
      <span class="core relative flex size-20 items-center justify-center rounded-full bg-fill-strong text-fg-muted transition-colors duration-300">
        <Mic class="size-8" strokeWidth={1.75} />
      </span>
    </div>
    <p class="text-base font-medium text-fg-muted" aria-live="polite">{labels[voice.state]}</p>
    {#if voice.transcript}<p class="text-lg text-fg-muted">{voice.transcript}</p>{/if}
    {#if voice.response}<p class="max-h-[40dvh] overflow-y-auto text-lg text-fg">{voice.response}</p>{/if}
    {#if voice.error}<p class="text-base text-danger">{voice.error}</p>{/if}
  </div>
</div>

<style>
  .ring {
    position: absolute;
    inset: 0;
    border-radius: 9999px;
    border: 1.5px solid var(--color-accent);
    opacity: 0;
  }
  [data-state="listening"] .core,
  [data-state="speaking"] .core {
    background: var(--color-accent);
    color: var(--color-accent-fg);
  }
  [data-state="listening"] .ring,
  [data-state="speaking"] .ring {
    animation: ripple 2s var(--ease-out) infinite;
  }
  [data-state="processing"] .core {
    animation: breathe 1.6s ease-in-out infinite;
  }
  @keyframes ripple {
    from {
      transform: scale(0.65);
      opacity: 0.5;
    }
    to {
      transform: scale(1.35);
      opacity: 0;
    }
  }
  @keyframes breathe {
    50% {
      transform: scale(1.05);
    }
  }
</style>
