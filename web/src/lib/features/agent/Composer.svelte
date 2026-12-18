<script lang="ts">
import ArrowUp from "@lucide/svelte/icons/arrow-up";
import FileText from "@lucide/svelte/icons/file-text";
import Mic from "@lucide/svelte/icons/mic";
import Phone from "@lucide/svelte/icons/phone";
import Plus from "@lucide/svelte/icons/plus";
import Square from "@lucide/svelte/icons/square";
import X from "@lucide/svelte/icons/x";
import { chat } from "#lib/stores/chat.svelte.ts";
import { dictation } from "#lib/stores/dictation.svelte.ts";
import IconButton from "#lib/ui/IconButton.svelte";
import Spinner from "#lib/ui/Spinner.svelte";
import Textarea from "#lib/ui/Textarea.svelte";
import AudioWaveform from "./AudioWaveform.svelte";

/** Starts a voice call. The composer only offers the entry point. */
let { onVoice }: { onVoice?: () => void } = $props();

let textarea = $state<HTMLTextAreaElement>();
let fileInput = $state<HTMLInputElement>();
let transcript = $state<HTMLDivElement>();

$effect(() => {
  if (transcript && dictation.text + dictation.preview) {
    transcript.scrollTop = transcript.scrollHeight;
  }
});

let canSend = $derived(
  (chat.draft.trim().length > 0 || chat.attachments.length > 0) &&
    chat.uploading === 0,
);

$effect(() => {
  if (chat.focusRequest) textarea?.focus();
});

function onkeydown(e: KeyboardEvent) {
  if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
    e.preventDefault();
    void chat.send();
  } else if (e.key === "Escape") {
    textarea?.blur();
  }
}

function onpaste(e: ClipboardEvent) {
  const files = [...(e.clipboardData?.files ?? [])];
  if (files.length) {
    e.preventDefault();
    void chat.attach(files);
  }
}
</script>

<!-- Sits in the page's reading column, aligned with the timeline and title. -->
<div class="w-full max-w-column shrink-0 px-gutter pt-1 pb-3 md:pb-5">
  {#if chat.attachments.length > 0 || chat.uploading > 0}
    <div class="mb-2 flex flex-wrap gap-1.5">
      {#each chat.attachments as name, i (name)}
        <span class="inline-flex h-ctl-sm items-center gap-1.5 rounded-md bg-fill pr-0.5 pl-2 text-sm text-fg-muted">
          <FileText class="size-3.5" strokeWidth={1.75} />
          <span class="max-w-40 truncate">{name}</span>
          <IconButton size="sm" icon={X} label="Remove {name}" tooltip={false} class="size-6" onclick={() => chat.detach(i)} />
        </span>
      {/each}
      {#if chat.uploading > 0}
        <span class="inline-flex h-ctl-sm items-center gap-2 rounded-md bg-fill px-2 text-sm text-fg-subtle">
          <Spinner class="size-3 border-[1.5px]" /> Uploading
        </span>
      {/if}
    </div>
  {/if}

  <div
    class="flex items-end gap-1 rounded-xl border border-border-strong bg-raised p-1 shadow-[0_1px_2px_oklch(0_0_0/0.06)] transition-[border-color,box-shadow] focus-within:border-accent/50 focus-within:shadow-[0_0_0_3px_var(--color-selected)]"
  >
    <IconButton icon={Plus} label="Attach files" onclick={() => fileInput?.click()} />

    {#if dictation.state === "idle"}
      <Textarea
        bind:ref={textarea}
        bind:value={chat.draft}
        placeholder="Message the agent"
        aria-label="Message"
        class="py-[calc((var(--spacing-ctl-md)-var(--text-base--line-height))/2)]"
        {onkeydown}
        {onpaste}
      />
    {:else}
      <div class="flex min-h-ctl-md min-w-0 flex-1 items-center gap-2 px-1" aria-live="polite">
        {#if dictation.state === "failed"}
          <span class="text-sm text-fg-muted">Transcription failed. Recording kept in this tab.</span>
        {:else if dictation.text || dictation.preview}
          <div bind:this={transcript} class="max-h-24 min-w-0 flex-1 overflow-y-auto py-1 text-base wrap-anywhere">
            {dictation.text} <span class="text-fg-subtle">{dictation.preview}</span>
          </div>
          {#if dictation.state === "transcribing"}<Spinner class="size-3.5" />{/if}
        {:else if dictation.state === "recording"}
          {#if dictation.local}
            <span class="text-sm text-fg-muted">Recording locally</span>
          {:else}
            <div class="h-ctl-md min-w-0 flex-1">
              <AudioWaveform frame={dictation.frame} />
            </div>
          {/if}
        {:else}
          <span class="flex items-center gap-2 text-base text-fg-subtle"><Spinner class="size-3.5" />{dictation.state === "starting" ? "Starting" : "Transcribing"}</span>
        {/if}
      </div>
    {/if}

    {#if dictation.state === "recording"}
      <IconButton icon={Square} label="Stop and edit" onclick={() => dictation.stop()} />
      <IconButton icon={ArrowUp} variant="primary" label="Send" class="rounded-full" onclick={() => dictation.stop(true)} />
    {:else if dictation.state === "failed"}
      <button class="h-ctl-md px-2 text-sm text-accent" onclick={() => dictation.retry()}>Retry</button>
      <IconButton icon={X} label="Discard recording" onclick={() => dictation.reset()} />
    {:else if dictation.state !== "idle"}
      <!-- Wait for the complete transcript before enabling any send action. -->
    {:else if chat.processing && !canSend}
      <IconButton icon={Square} variant="primary" label="Stop" class="rounded-full [&_svg]:size-3.5 [&_svg]:fill-current" onclick={() => chat.stop()} />
    {:else if canSend}
      <IconButton icon={ArrowUp} variant="primary" label="Send" shortcut="enter" class="rounded-full" onclick={() => chat.send()} />
    {:else}
      <IconButton
        icon={Mic}
        label="Dictate"
        onclick={() => dictation.start()}
      />
      {#if onVoice}
        <IconButton icon={Phone} label="Start a voice call" onclick={onVoice} />
      {/if}
    {/if}
  </div>
  <input
    bind:this={fileInput}
    type="file"
    multiple
    hidden
    onchange={(e) => {
      const input = e.currentTarget;
      if (input.files) void chat.attach([...input.files]);
      input.value = "";
    }}
  />
</div>
