<script lang="ts">
import type { Ref } from "#lib/domain/mentions.ts";
import Prose from "#lib/features/agent/Prose.svelte";
import MentionField from "#lib/features/mentions/MentionField.svelte";
import SegmentedControl from "#lib/ui/SegmentedControl.svelte";

// A project's description in Markdown: write it, or preview how it reads.
let { value = $bindable(""), self }: { value?: string; self?: Ref } = $props();
const id = $props.id();

let tab = $state<"write" | "preview">("write");
</script>

<div class="flex flex-col gap-1.5">
  <div class="flex items-center justify-between gap-3">
    <label for={id} class="text-sm font-medium text-fg-muted">About</label>
    <SegmentedControl
      size="sm"
      label="About"
      bind:value={tab}
      options={[
        { value: "write", label: "Write" },
        { value: "preview", label: "Preview" },
      ]}
    />
  </div>
  {#if tab === "write"}
    <MentionField
      {id}
      {self}
      bind:value
      maxHeight={320}
      placeholder="What it is, why it matters, how it works"
      class="control-well min-h-24 px-2.5 py-1.5"
    />
    <p class="text-sm text-fg-subtle">Supports Markdown. Type @ to mention a task, note or project.</p>
  {:else}
    <div class="control-well min-h-24 px-2.5 py-1.5">
      {#if value.trim()}
        <Prose source={value} />
      {:else}
        <p class="text-fg-subtle">Nothing to preview yet.</p>
      {/if}
    </div>
  {/if}
</div>
