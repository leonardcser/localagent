<script lang="ts">
import StickyNote from "@lucide/svelte/icons/sticky-note";
import { notes } from "#lib/stores/notes.svelte.ts";
import MentionField from "#lib/features/mentions/MentionField.svelte";

let {
  projectId,
  placeholder = "Write down a thought",
  ref = $bindable(),
}: {
  /** The project new notes go to; none for a note on its own. */
  projectId?: string;
  placeholder?: string;
  ref?: HTMLTextAreaElement;
} = $props();

let text = $state("");

function submit() {
  if (!text.trim()) return;
  notes.add({ text, projectId: projectId ?? null });
  text = "";
}
</script>

<div class="px-[calc(var(--spacing-gutter)-0.5rem)]">
  <div class="flex min-h-row items-start gap-3 rounded-md px-2 focus-within:bg-hover">
    <StickyNote class="mt-[calc((var(--spacing-row)-1rem)/2)] size-4 shrink-0 text-fg-subtle" strokeWidth={1.75} aria-hidden="true" />
    <MentionField
      bind:value={text}
      bind:ref
      {placeholder}
      aria-label="New note"
      enterkeyhint="done"
      maxHeight={240}
      class="bg-transparent py-[calc((var(--spacing-row)-1.5rem)/2)] leading-6"
      onkeydown={(e) => {
        if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
          e.preventDefault();
          submit();
        } else if (e.key === "Escape") {
          text = "";
          e.currentTarget.blur();
        }
      }}
    />
  </div>
</div>
