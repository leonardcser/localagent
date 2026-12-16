<script lang="ts">
import { onMount, untrack } from "svelte";
import { goto } from "$app/navigation";
import type { Picture } from "#lib/api/projects.ts";
import type { Project, ProjectPatch, ProjectStatus } from "#lib/api/types.ts";
import {
  projectHref,
  projectStatuses,
  statusLabels,
} from "#lib/domain/projects.ts";
import LookPicker from "#lib/features/icons/LookPicker.svelte";
import { links } from "#lib/stores/links.svelte.ts";
import { projects } from "#lib/stores/projects.svelte.ts";
import { tags } from "#lib/stores/tags.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Dialog from "#lib/ui/Dialog.svelte";
import Field from "#lib/ui/Field.svelte";
import Input from "#lib/ui/Input.svelte";
import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
import Select from "#lib/ui/Select.svelte";
import AboutField from "./AboutField.svelte";
import PicturePicker from "./PicturePicker.svelte";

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
/** A new picture, or null to remove it; undefined keeps it. */
let picture = $state<Picture>();
onMount(() => void links.load());
let projectLinks = $derived(
  initial ? links.list.filter((l) => l.projectId === initial.id) : [],
);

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
  const id = initial?.id ?? projects.add(patch).id;
  if (initial) void projects.update(id, patch);
  if (picture !== undefined) void projects.setPicture(id, picture);
  if (!initial) void goto(projectHref(id));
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
    <div class="flex flex-col gap-1">
      <PicturePicker project={initial} links={projectLinks} bind:picture />
      <LookPicker bind:icon bind:hue />
    </div>
    <AboutField bind:value={description} />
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
