<script lang="ts">
import type { Project } from "#lib/api/types.ts";
import { extractUrl } from "#lib/domain/links.ts";
import { links } from "#lib/stores/links.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Dialog from "#lib/ui/Dialog.svelte";
import Field from "#lib/ui/Field.svelte";
import Input from "#lib/ui/Input.svelte";

// Puts a link in a project: a new one, or a saved one with the same address.
let { project, open = $bindable() }: { project: Project; open: boolean } =
  $props();
const formId = $props.id();

let draft = $state("");
let invalid = $state(false);

async function add(e: Event) {
  e.preventDefault();
  const url = extractUrl(draft);
  if (!url) {
    invalid = true;
    return;
  }
  const projectId = project.id;
  open = false;
  await links.load();
  const existing = links.list.find((l) => l.url === url);
  if (existing) void links.update(existing.id, { projectId });
  else links.add({ url, projectId });
}
</script>

<Dialog bind:open title="Add link" subtitle={project.title} size="sm">
  <form id={formId} onsubmit={add}>
    <Field label="URL" error={invalid ? "Enter a full link, such as https://example.com" : undefined}>
      <Input
        bind:value={draft}
        placeholder="Its repository, website or docs"
        aria-invalid={invalid}
        inputmode="url"
        autocomplete="off"
        autocapitalize="off"
        spellcheck="false"
        enterkeyhint="done"
        autofocus
        oninput={() => (invalid = false)}
      />
    </Field>
  </form>
  {#snippet footer()}
    <Button variant="primary" type="submit" form={formId} disabled={!draft.trim()}>Add link</Button>
  {/snippet}
</Dialog>
