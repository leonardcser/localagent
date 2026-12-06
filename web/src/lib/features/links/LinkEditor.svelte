<script lang="ts">
import type { Link } from "#lib/api/types.ts";
import { extractUrl, parseTags } from "#lib/domain/links.ts";
import { links } from "#lib/stores/links.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Dialog from "#lib/ui/Dialog.svelte";
import Input from "#lib/ui/Input.svelte";
import Textarea from "#lib/ui/Textarea.svelte";

/** Edits one link; `link` is null while closed. */
let { link = $bindable() }: { link: Link | null } = $props();

let url = $state("");
let title = $state("");
let note = $state("");
let tags = $state("");
let invalid = $state(false);

let open = $derived(link !== null);

// Load the fields each time a link is opened.
$effect.pre(() => {
  if (!link) return;
  url = link.url;
  title = link.title ?? "";
  note = link.description ?? "";
  tags = (link.tags ?? []).join(", ");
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
    description: note.trim() || null,
    tags: parseTags(tags),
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

const labelClass = "text-sm font-medium text-fg-muted";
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
  <form class="flex min-h-0 flex-col" onsubmit={save} {onkeydown}>
    <div class="flex flex-col gap-3 overflow-y-auto px-4 pt-3 pb-4">
      <div class="flex flex-col gap-1.5">
        <span id="link-url" class={labelClass}>URL</span>
        <Input
          bind:value={url}
          aria-labelledby="link-url"
          aria-invalid={invalid}
          type="url"
          inputmode="url"
          autocomplete="off"
          spellcheck="false"
          oninput={() => (invalid = false)}
        />
        {#if invalid}<p class="text-sm text-danger">Enter a full link, such as https://example.com</p>{/if}
      </div>
      <div class="flex flex-col gap-1.5">
        <span id="link-title" class={labelClass}>Title</span>
        <Input bind:value={title} aria-labelledby="link-title" placeholder="Shown instead of the address" />
      </div>
      <div class="flex flex-col gap-1.5">
        <span id="link-note" class={labelClass}>Note</span>
        <div
          class="rounded-md bg-fill px-2.5 py-1.5 shadow-[inset_0_0_0_1px_var(--color-border)] transition-shadow focus-within:shadow-[inset_0_0_0_1px_var(--color-accent),0_0_0_3px_var(--color-selected)]"
        >
          <Textarea bind:value={note} aria-labelledby="link-note" maxHeight={160} placeholder="Why it's worth reading" />
        </div>
      </div>
      <div class="flex flex-col gap-1.5">
        <span id="link-tags" class={labelClass}>Tags</span>
        <Input bind:value={tags} aria-labelledby="link-tags" placeholder="Comma separated" autocomplete="off" />
      </div>
    </div>
    <footer class="flex items-center gap-2 border-t border-border px-4 py-3">
      <Button variant="danger" onclick={remove}>Delete</Button>
      <Button variant="ghost" class="ml-auto" onclick={close}>Cancel</Button>
      <Button variant="primary" type="submit">Save</Button>
    </footer>
  </form>
</Dialog>
