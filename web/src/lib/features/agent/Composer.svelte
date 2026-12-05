<script lang="ts">
import ArrowUp from "@lucide/svelte/icons/arrow-up";
import FileText from "@lucide/svelte/icons/file-text";
import Headphones from "@lucide/svelte/icons/headphones";
import Mic from "@lucide/svelte/icons/mic";
import Paperclip from "@lucide/svelte/icons/paperclip";
import Plus from "@lucide/svelte/icons/plus";
import Square from "@lucide/svelte/icons/square";
import X from "@lucide/svelte/icons/x";
import { chat } from "#lib/stores/chat.svelte.ts";
import { dictation } from "#lib/stores/dictation.svelte.ts";
import IconButton from "#lib/ui/IconButton.svelte";
import Menu from "#lib/ui/Menu.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import Spinner from "#lib/ui/Spinner.svelte";
import Textarea from "#lib/ui/Textarea.svelte";
import AudioWaveform from "./AudioWaveform.svelte";

/** Starts voice mode. The composer only offers the entry point. */
let { onVoice }: { onVoice?: () => void } = $props();

let textarea = $state<HTMLTextAreaElement>();
let fileInput = $state<HTMLInputElement>();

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

<div class="shrink-0 px-gutter pt-1 pb-3 md:pb-5">
  <div class="mx-auto max-w-190">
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
      <Menu align="start">
        {#snippet trigger({ props })}
          <IconButton {...props} icon={Plus} label="Add" />
        {/snippet}
        <MenuItem icon={Paperclip} label="Attach files" onSelect={() => fileInput?.click()} />
        {#if onVoice}
          <MenuItem icon={Headphones} label="Voice mode" onSelect={onVoice} />
        {/if}
      </Menu>

      {#if dictation.state === "idle"}
        <Textarea
          bind:ref={textarea}
          bind:value={chat.draft}
          placeholder="Message the agent"
          aria-label="Message"
          class="min-h-ctl-md py-1.5"
          {onkeydown}
          {onpaste}
        />
      {:else}
        <div class="flex h-ctl-md min-w-0 flex-1 items-center px-1" aria-live="polite">
          {#if dictation.state === "recording"}
            <AudioWaveform mode="recording" stream={dictation.stream} />
          {:else}
            <span class="flex items-center gap-2 text-base text-fg-subtle"><Spinner class="size-3.5" />Transcribing</span>
          {/if}
        </div>
      {/if}

      {#if dictation.state === "recording"}
        <IconButton icon={Square} label="Stop and edit" onclick={() => dictation.stop()} />
        <IconButton icon={ArrowUp} variant="primary" label="Send" class="rounded-full" onclick={() => dictation.stop(true)} />
      {:else if canSend}
        <IconButton icon={ArrowUp} variant="primary" label="Send" shortcut="enter" class="rounded-full" onclick={() => chat.send()} />
      {:else}
        <IconButton
          icon={Mic}
          label="Dictate"
          disabled={dictation.state === "transcribing"}
          onclick={() => dictation.start()}
        />
      {/if}
    </div>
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
