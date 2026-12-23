<script lang="ts">
import { voice } from "#lib/features/voice/voice.svelte.ts";
import ArrowDown from "@lucide/svelte/icons/arrow-down";
import MessageCircle from "@lucide/svelte/icons/message-circle";
import Upload from "@lucide/svelte/icons/upload";
import { onMount, tick } from "svelte";
import { chat } from "#lib/stores/chat.svelte.ts";
import EmptyState from "#lib/ui/EmptyState.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import Page from "#lib/ui/Page.svelte";
import Skeleton from "#lib/ui/Skeleton.svelte";
import { live } from "#lib/stores/live.svelte.ts";
import CodingDecision from "./CodingDecision.svelte";
import Composer from "./Composer.svelte";
import Timeline from "./Timeline.svelte";

/** Entries rendered at once; scrolling up reveals more in steps. */
const STEP = 40;

let scrollEl = $state<HTMLElement>();
let limit = $state(STEP);
let pinned = $state(true);
let dragging = $state(false);
/** The scroll area as last seen, to tell the user's scrolling from layout. */
let seen = { top: 0, content: 0, view: 0 };

let visible = $derived.by(() => {
  const list = chat.entries.filter((e) => !(e.kind === "card" && e.dismissed));
  return list.filter(
    (e, i) => e.kind !== "day" || (list[i + 1] && list[i + 1].kind !== "day"),
  );
});

// The window keeps the day heading of its first entry.
let windowed = $derived.by(() => {
  const start = Math.max(0, visible.length - limit);
  const slice = visible.slice(start);
  if (slice[0] && slice[0].kind !== "day") {
    for (let i = start - 1; i >= 0; i--) {
      if (visible[i].kind === "day") return [visible[i], ...slice];
    }
  }
  return slice;
});

let hasMore = $derived(visible.length > limit || chat.hasMore);
let thinking = $derived(
  chat.processing &&
    visible.at(-1)?.kind !== "trace" &&
    !live.confirmations.length,
);

function look(el: HTMLElement) {
  return {
    top: el.scrollTop,
    content: el.scrollHeight,
    view: el.clientHeight,
  };
}

function toBottom() {
  if (!scrollEl) return;
  scrollEl.scrollTop = scrollEl.scrollHeight;
  pinned = true;
  seen = look(scrollEl);
}

async function showEarlier() {
  if (!scrollEl || !hasMore || chat.loadingEarlier) return;
  const fromBottom = scrollEl.scrollHeight - scrollEl.scrollTop;
  if (visible.length <= limit + STEP) await chat.loadEarlier();
  limit += STEP;
  await tick();
  scrollEl.scrollTop = scrollEl.scrollHeight - fromBottom;
}

// Only the user scrolling up unpins. The browser also moves the position up
// when the content shrinks or the view grows, as when the keyboard closes.
function onscroll() {
  if (!scrollEl) return;
  const now = look(scrollEl);
  const resized = now.content !== seen.content || now.view !== seen.view;
  if (now.content - now.top - now.view < 48) pinned = true;
  else if (!resized && now.top < seen.top) pinned = false;
  seen = now;
  if (now.top < 300) void showEarlier();
}

// Stay at the bottom while the content grows (new messages, late markdown)
// or the view changes (the keyboard, a taller composer).
$effect(() => {
  const content = scrollEl?.firstElementChild;
  if (!scrollEl || !content) return;
  const ro = new ResizeObserver(() => {
    if (pinned) toBottom();
  });
  ro.observe(content);
  ro.observe(scrollEl);
  return () => ro.disconnect();
});

// Sending always brings the conversation back to the latest message.
$effect(() => {
  const last = chat.items.at(-1);
  if (last?.type === "message" && last.role === "user") {
    pinned = true;
    void tick().then(toBottom);
  }
});

onMount(() => {
  chat.viewing = true;
  chat.unread = 0;
  void chat
    .load()
    .then(() => tick())
    .then(toBottom);
  return () => {
    chat.viewing = false;
  };
});

let dragDepth = 0;
function ondragenter(e: DragEvent) {
  if (!e.dataTransfer?.types.includes("Files")) return;
  e.preventDefault();
  dragDepth++;
  dragging = true;
}
function ondragleave() {
  dragDepth = Math.max(0, dragDepth - 1);
  if (dragDepth === 0) dragging = false;
}
function ondrop(e: DragEvent) {
  e.preventDefault();
  dragDepth = 0;
  dragging = false;
  if (e.dataTransfer?.files.length) void chat.attach([...e.dataTransfer.files]);
}
</script>

<svelte:head><title>Agent · localagent</title></svelte:head>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="relative h-full"
  {ondragenter}
  {ondragleave}
  ondragover={(e) => e.preventDefault()}
  {ondrop}
>
  <Page title="Agent" bind:scrollEl {onscroll}>
    <div class="flex flex-1 flex-col px-gutter pb-4" aria-live="polite" aria-relevant="additions">
      {#if !chat.loaded}
        <div class="mt-auto flex flex-col gap-6">
          <Skeleton class="h-16 w-full rounded-lg" />
          <Skeleton class="ml-auto h-9 w-1/2 rounded-xl" />
          <div class="flex flex-col gap-2"><Skeleton class="h-4 w-11/12" /><Skeleton class="h-4 w-3/4" /></div>
        </div>
      {:else if visible.length === 0 && !live.confirmations.length}
        <EmptyState
          icon={MessageCircle}
          title="Ask anything"
          description="Plan your day, add tasks, set reminders. The agent's check-ins show up here too."
        />
      {:else}
        <div class="mt-auto">
          {#if hasMore}
            <div class="flex justify-center py-2">
              <button type="button" class="text-sm text-fg-subtle hover:text-fg-muted" onclick={showEarlier}>
                Show earlier messages
              </button>
            </div>
          {/if}
          <Timeline entries={windowed} />
          {#each live.confirmations as card (card.id)}
            <div class="pt-5"><CodingDecision {...card} /></div>
          {/each}
          {#if thinking}
            <div class="pt-4 text-sm text-fg-subtle">
              <span class="thinking">Thinking</span>
            </div>
          {/if}
        </div>
      {/if}
    </div>
    {#snippet footer()}
      <!-- The reading column's width, so the button centers on the messages. -->
      <div class="relative w-full max-w-column">
        {#if !pinned}
          <div class="absolute -top-12 left-1/2 -translate-x-1/2">
            <IconButton
              icon={ArrowDown}
              label="Jump to latest"
              variant="secondary"
              class="rounded-full bg-raised shadow-float"
              onclick={toBottom}
            />
          </div>
        {/if}
        <Composer onVoice={() => voice.start()} />
      </div>
    {/snippet}
  </Page>

  {#if dragging}
    <div class="pointer-events-none absolute inset-3 z-20 flex flex-col items-center justify-center gap-2 rounded-xl border-2 border-dashed border-accent/60 bg-bg/85 text-fg-muted backdrop-blur-sm">
      <Upload class="size-6 text-accent" strokeWidth={1.75} />
      <span class="text-base font-medium">Drop files to attach</span>
    </div>
  {/if}
</div>

<style>
  .thinking {
    background: linear-gradient(
        90deg,
        var(--color-fg-subtle) 30%,
        var(--color-fg) 50%,
        var(--color-fg-subtle) 70%
      )
      0 0 / 200% 100%;
    background-clip: text;
    -webkit-text-fill-color: transparent;
    animation: shimmer 1.8s linear infinite;
  }
  @keyframes shimmer {
    to {
      background-position: -200% 0;
    }
  }
</style>
