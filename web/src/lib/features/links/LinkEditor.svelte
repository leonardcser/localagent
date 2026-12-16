<script lang="ts">
import type { Link } from "#lib/api/types.ts";
import { extractUrl } from "#lib/domain/links.ts";
import { parseTags } from "#lib/domain/tags.ts";
import { links } from "#lib/stores/links.svelte.ts";
import { projects } from "#lib/stores/projects.svelte.ts";
import { tags as tagStore } from "#lib/stores/tags.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Dialog from "#lib/ui/Dialog.svelte";
import Field from "#lib/ui/Field.svelte";
import Input from "#lib/ui/Input.svelte";
import Select from "#lib/ui/Select.svelte";
import Textarea from "#lib/ui/Textarea.svelte";

/** Edits one link; `link` is null while closed. */
let { link = $bindable() }: { link: Link | null } = $props();
const formId = $props.id();

let url = $state("");
let title = $state("");
let note = $state("");
let tags = $state("");
let projectId = $state("");
let invalid = $state(false);

let open = $derived(link !== null);
/** Active projects, and the link's own even when it is not. */
let choices = $derived(
  projects.list.filter(
    (p) => p.status === "active" || p.id === link?.projectId,
  ),
);

// Load the fields each time a link is opened.
$effect.pre(() => {
  if (!link) return;
  url = link.url;
  title = link.title ?? "";
  note = link.notes ?? "";
  tags = link.tagIds.map((id) => tagStore.path(id)).join(", ");
  projectId = link.projectId ?? "";
  invalid = false;
});

function close() {
  link = null;
}

async function save(e?: Event) {
  e?.preventDefault();
  if (!link) return;
  const parsed = extractUrl(url);
  if (!parsed) {
    invalid = true;
    return;
  }
  const id = link.id;
  close();
  await links.update(id, {
    url: parsed,
    title: title.trim() || null,
    notes: note.trim() || null,
    tagIds: tagStore.ensure(parseTags(tags)),
    projectId: projectId || null,
  });
}

function remove() {
  if (!link) return;
  const id = link.id;
  close();
  links.remove(id);
}

function onkeydown(e: KeyboardEvent) {
  if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) void save(e);
}
</script>

<Dialog
  bind:open={
    () => open,
    (v) => {
      if (!v) close();
    }
  }
  title="Edit link"
>
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions: ⌘↵ saves from any field -->
  <form id={formId} class="flex flex-col gap-4" onsubmit={save} {onkeydown}>
    <Field label="URL" error={invalid ? "Enter a full link, such as https://example.com" : undefined}>
      <Input
        bind:value={url}
        aria-invalid={invalid}
        type="url"
        inputmode="url"
        autocomplete="off"
        spellcheck="false"
        oninput={() => (invalid = false)}
      />
    </Field>
    <Field label="Title">
      <Input bind:value={title} placeholder="Shown instead of the address" />
    </Field>
    <Field label="Note">
      <Textarea bind:value={note} maxHeight={160} placeholder="Why it's worth reading" class="control-well min-h-ctl-md px-2.5 py-1.5" />
    </Field>
    <Field label="Tags">
      <Input bind:value={tags} placeholder="Comma separated" autocomplete="off" />
    </Field>
    {#if choices.length}
      <Field label="Project">
        <Select bind:value={projectId}>
          <option value="">No project</option>
          {#each choices as p (p.id)}<option value={p.id}>{p.title}</option>{/each}
        </Select>
      </Field>
    {/if}
  </form>
  {#snippet footer()}
    <Button variant="danger" class="mr-auto" onclick={remove}>Delete</Button>
    <Button variant="primary" type="submit" form={formId}>Save</Button>
  {/snippet}
</Dialog>
