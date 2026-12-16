<script lang="ts">
import { untrack } from "svelte";
import { goto } from "$app/navigation";
import type { Project, ProjectPatch, ProjectStatus } from "#lib/api/types.ts";
import {
  projectHref,
  projectStatuses,
  statusLabels,
} from "#lib/domain/projects.ts";
import LookPicker from "#lib/features/icons/LookPicker.svelte";
import { projects } from "#lib/stores/projects.svelte.ts";
import { tags } from "#lib/stores/tags.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Dialog from "#lib/ui/Dialog.svelte";
import Field from "#lib/ui/Field.svelte";
import Input from "#lib/ui/Input.svelte";
import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
import Select from "#lib/ui/Select.svelte";
import Textarea from "#lib/ui/Textarea.svelte";

let { project, open = $bindable() }: { project?: Project; open: boolean } =
  $props();
const formId = $props.id();
const initial = untrack(() => project);

let title = $state(initial?.title ?? "");
let description = $state(initial?.description ?? "");
let icon = $state(initial?.icon ?? "work");
let hue = $state(initial?.hue);
let tagId = $state(initial?.tagId ?? "");
let status = $state<ProjectStatus>(initial?.status ?? "active");

let areas = $derived(
  tags.all
    .map((t) => ({ id: t.id, path: tags.path(t.id) }))
    .sort((a, b) => a.path.localeCompare(b.path)),
);

let patch = $derived<ProjectPatch & { title: string }>({
  title: title.trim(),
  description: description.trim() || null,
  icon,
  hue: hue ?? null,
  tagId: tagId || null,
  status,
});

function save(e?: Event) {
  e?.preventDefault();
  if (!patch.title) return;
  open = false;
  if (initial) void projects.update(initial.id, patch);
  else void goto(projectHref(projects.add(patch).id));
}

function remove() {
  if (!initial) return;
  projects.remove(initial.id);
  open = false;
}

function onkeydown(e: KeyboardEvent) {
  if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) save(e);
}
</script>

<Dialog bind:open title={initial ? "Edit project" : "New project"} size="md">
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions: ⌘↵ saves from any field -->
  <form id={formId} class="flex flex-col gap-5" onsubmit={save} {onkeydown}>
    <Field label="Project">
      <Input bind:value={title} placeholder="Garden" required maxlength={200} autofocus />
    </Field>
    <LookPicker bind:icon bind:hue />
    <Field label="About">
      <Textarea bind:value={description} maxHeight={160} placeholder="What it is and why it matters" class="control-well min-h-ctl-md px-2.5 py-1.5" />
    </Field>
    {#if areas.length}
      <Field label="Area">
        <Select bind:value={tagId}>
          <option value="">No area</option>
          {#each areas as a (a.id)}<option value={a.id}>{a.path}</option>{/each}
        </Select>
      </Field>
    {/if}
    {#if initial}
      <Field label="Status" hint={status === "paused" ? "On hold: it leaves the sidebar until you resume it." : undefined}>
        <SegmentedControl label="Status" bind:value={status} options={projectStatuses.map((s) => ({ value: s, label: statusLabels[s] }))} />
      </Field>
    {/if}
  </form>
  {#snippet footer()}
    {#if initial}<Button variant="danger" class="mr-auto" onclick={remove}>Delete</Button>{/if}
    <Button variant="primary" type="submit" form={formId} disabled={!patch.title}>{initial ? "Save" : "Add project"}</Button>
  {/snippet}
</Dialog>
