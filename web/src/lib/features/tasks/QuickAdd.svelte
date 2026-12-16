<script lang="ts">
import Flag from "@lucide/svelte/icons/flag";
import Plus from "@lucide/svelte/icons/plus";
import Repeat from "@lucide/svelte/icons/repeat";
import { onMount } from "svelte";
import type { TaskPatch } from "#lib/api/types.ts";
import { priorityTone } from "#lib/domain/priority.ts";
import { hasMetadata, parseQuickAdd } from "#lib/domain/quickAdd.ts";
import { shortRecurrence } from "#lib/domain/recurrence.ts";
import { deadlineFields, dueFields } from "#lib/domain/taskDates.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { tags } from "#lib/stores/tags.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import DateChip from "#lib/ui/DateChip.svelte";
import LinkChip from "#lib/ui/LinkChip.svelte";
import Tag from "#lib/ui/Tag.svelte";
import { taskUi } from "./taskUi.svelte.ts";

let {
  defaults = {},
  placeholder = "New task",
}: {
  /** Fields of the list ("due today", "in this area") unless typed otherwise. */
  defaults?: TaskPatch;
  placeholder?: string;
} = $props();

let text = $state("");
let input = $state<HTMLInputElement>();
let focused = $state(false);

let parsed = $derived(
  parseQuickAdd(
    text,
    clock.today,
    tags.all.map((t) => tags.path(t.id)),
  ),
);

function focus() {
  input?.scrollIntoView({ block: "nearest" });
  input?.focus();
}

onMount(() => {
  taskUi.startNew = focus;
  return () => {
    if (taskUi.startNew === focus) taskUi.startNew = null;
  };
});

// A new task asked for from another page lands here after navigation.
$effect(() => {
  if (taskUi.focusNew && input) {
    taskUi.focusNew = false;
    focus();
  }
});

function submit() {
  const q = parsed;
  if (!q.title) return;
  const tagIds = [
    ...new Set([...(defaults.tagIds ?? []), ...tags.ensure(q.tags)]),
  ];
  void tasks.add({
    ...defaults,
    ...(q.due && dueFields(q.due)),
    ...(q.deadline && deadlineFields(q.deadline)),
    title: q.title,
    tagIds,
    priority: q.priority === "none" ? defaults.priority : q.priority,
    ...(q.rrule && { rrule: q.rrule, repeatFrom: "due" as const }),
    url: q.url,
  });
  text = "";
}
</script>

<div class="px-[calc(var(--spacing-gutter)-0.5rem)]">
  <div class="flex min-h-row items-center gap-3 rounded-md px-2 focus-within:bg-hover">
    <span
      class="flex size-4.5 shrink-0 items-center justify-center rounded-full text-fg-subtle shadow-[inset_0_0_0_1.5px_var(--color-border-strong)] touch:size-5.5"
      aria-hidden="true"
    >
      <Plus class="size-3 touch:size-3.5" strokeWidth={2.5} />
    </span>
    <input
      bind:this={input}
      bind:value={text}
      type="text"
      enterkeyhint="done"
      autocomplete="off"
      aria-label="New task"
      placeholder={focused ? "Essay mon by fri #school !high" : placeholder}
      class="h-row min-w-0 flex-1 bg-transparent text-base text-fg outline-none placeholder:text-fg-subtle"
      onfocus={() => (focused = true)}
      onblur={() => (focused = false)}
      onkeydown={(e) => {
        if (e.key === "Enter" && !e.isComposing) {
          e.preventDefault();
          submit();
        } else if (e.key === "Escape") {
          text = "";
          input?.blur();
        }
      }}
    />
    {#if text && hasMetadata(parsed)}
      <span class="flex shrink-0 items-center gap-2 text-sm text-fg-subtle" aria-live="polite">
        {#if parsed.url}<LinkChip url={parsed.url} />{/if}
        {#each parsed.tags as tag (tag)}<Tag {tag} />{/each}
        {#if parsed.rrule}
          <span class="inline-flex items-center gap-1"><Repeat class="size-3.5" strokeWidth={1.75} />{shortRecurrence(parsed.rrule)}</span>
        {/if}
        {#if parsed.due}<DateChip due={parsed.due} />{/if}
        {#if parsed.deadline}<DateChip due={parsed.deadline} deadline />{/if}
        {#if parsed.priority !== "none"}
          <Flag class="size-3.5 fill-current {priorityTone[parsed.priority]}" strokeWidth={2} />
        {/if}
      </span>
    {/if}
  </div>
</div>
