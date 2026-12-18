<script lang="ts">
import Circle from "@lucide/svelte/icons/circle";
import FolderKanban from "@lucide/svelte/icons/folder-kanban";
import StickyNote from "@lucide/svelte/icons/sticky-note";
import { Popover } from "bits-ui";
import type { ComponentProps } from "svelte";
import {
  type Candidate,
  mentionCandidates,
  mentionText,
  type Ref,
  refKey,
  typedMention,
} from "#lib/domain/mentions.ts";
import { notes } from "#lib/stores/notes.svelte.ts";
import { projects } from "#lib/stores/projects.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import { caretRect } from "#lib/ui/caret.ts";
import { cn } from "#lib/ui/cn.ts";
import { floatingSurface } from "#lib/ui/menu.ts";
import Textarea from "#lib/ui/Textarea.svelte";

// A Textarea where typing @ offers tasks, notes and projects to mention.
// While the list shows, arrows, Enter, Tab and Escape belong to it.
let {
  value = $bindable(""),
  ref = $bindable(),
  self,
  onkeydown,
  oninput,
  onblur,
  ...rest
}: ComponentProps<typeof Textarea> & {
  /** The item being written, which it can't mention. */
  self?: Ref;
} = $props();

const listId = $props.id();
const icons = { task: Circle, note: StickyNote, project: FolderKanban };

let typed = $state<{ start: number; query: string } | null>(null);
let active = $state(0);
let matches = $derived(
  typed
    ? mentionCandidates(
        typed.query,
        { tasks: tasks.all, notes: notes.list, projects: projects.list },
        self,
      )
    : [],
);
let open = $derived(matches.length > 0);

function track() {
  const el = ref;
  const next =
    el && el.selectionStart === el.selectionEnd
      ? typedMention(el.value, el.selectionStart)
      : null;
  if (next?.query !== typed?.query || next?.start !== typed?.start) active = 0;
  typed = next;
}

function pick(match: Candidate) {
  const el = ref;
  const at = el && typedMention(el.value, el.selectionStart);
  typed = null;
  if (!el || !at) return;
  el.setRangeText(
    `${mentionText(match.ref, match.title)} `,
    at.start,
    el.selectionStart,
    "end",
  );
  el.dispatchEvent(new Event("input", { bubbles: true }));
}

const anchor = {
  getBoundingClientRect: () =>
    ref && typed ? caretRect(ref, typed.start) : new DOMRect(),
};
</script>

<Textarea
  bind:value
  bind:ref
  aria-autocomplete="list"
  aria-controls={open ? listId : undefined}
  aria-activedescendant={open ? `${listId}-${active}` : undefined}
  {...rest}
  oninput={(e) => {
    track();
    oninput?.(e);
  }}
  onkeyup={(e) => {
    if (["ArrowLeft", "ArrowRight", "Home", "End"].includes(e.key)) track();
  }}
  onclick={track}
  onblur={(e) => {
    typed = null;
    onblur?.(e);
  }}
  onkeydown={(e) => {
    if (open && !e.isComposing) {
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        const step = e.key === "ArrowDown" ? 1 : -1;
        active = (active + step + matches.length) % matches.length;
        return;
      }
      if (e.key === "Enter" || e.key === "Tab") {
        e.preventDefault();
        pick(matches[active]);
        return;
      }
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        typed = null;
        return;
      }
    }
    onkeydown?.(e);
  }}
/>

<Popover.Root {open} onOpenChange={(next) => !next && (typed = null)}>
  <Popover.Portal>
    <Popover.Content
      customAnchor={anchor}
      side="bottom"
      align="start"
      sideOffset={4}
      collisionPadding={8}
      trapFocus={false}
      onOpenAutoFocus={(e) => e.preventDefault()}
      onCloseAutoFocus={(e) => e.preventDefault()}
      class={cn(floatingSurface, "w-72 max-w-[calc(100vw-1rem)] p-1")}
    >
      <div id={listId} role="listbox" aria-label="Mention" class="flex flex-col">
        {#each matches as match, i (refKey(match.ref))}
          {@const Icon = icons[match.ref.kind]}
          <button
            type="button"
            role="option"
            tabindex="-1"
            id="{listId}-{i}"
            aria-selected={i === active}
            class={cn(
              "flex h-ctl-sm min-w-0 items-center gap-2 rounded-sm px-2 text-left text-base touch:h-ctl-md",
              i === active ? "bg-selected text-fg" : "text-fg-muted",
            )}
            onpointerdown={(e) => e.preventDefault()}
            onpointerenter={() => (active = i)}
            onclick={() => pick(match)}
          >
            <Icon class="size-icon shrink-0 text-fg-subtle" strokeWidth={1.75} aria-hidden="true" />
            <span class="truncate">{match.title}</span>
          </button>
        {/each}
      </div>
    </Popover.Content>
  </Popover.Portal>
</Popover.Root>
