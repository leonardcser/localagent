<script lang="ts">
import ExternalLink from "@lucide/svelte/icons/external-link";
import ImageIcon from "@lucide/svelte/icons/image";
import Pencil from "@lucide/svelte/icons/pencil";
import Plus from "@lucide/svelte/icons/plus";
import Trash2 from "@lucide/svelte/icons/trash-2";
import Unlink from "@lucide/svelte/icons/unlink";
import type { Link, Project } from "#lib/api/types.ts";
import { extractUrl, linkTitle } from "#lib/domain/links.ts";
import LinkEditor from "#lib/features/links/LinkEditor.svelte";
import SiteIcon from "#lib/features/links/SiteIcon.svelte";
import { links } from "#lib/stores/links.svelte.ts";
import { projects } from "#lib/stores/projects.svelte.ts";
import ContextMenu from "#lib/ui/ContextMenu.svelte";
import Input from "#lib/ui/Input.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import MenuSeparator from "#lib/ui/MenuSeparator.svelte";
import Popover from "#lib/ui/Popover.svelte";

// A project's links as chips: its repository, its website, its docs. A chip
// opens the link; right click or a long press edits it.
let { project }: { project: Project } = $props();

/** In the order they were added: the first is usually the main one. */
let list = $derived(
  links.list
    .filter((l) => l.projectId === project.id)
    .toSorted((a, b) => a.createdAt - b.createdAt),
);
let adding = $state(false);
let draft = $state("");
let invalid = $state(false);
let editing = $state<Link | null>(null);

const chip =
  "inline-flex h-ctl-sm max-w-72 items-center gap-1.5 rounded-full bg-fill px-2.5 text-sm text-fg shadow-[inset_0_0_0_1px_var(--color-border)] transition-colors hover:bg-fill-strong touch:h-ctl-md";

function add(e: Event) {
  e.preventDefault();
  const url = extractUrl(draft);
  if (!url) {
    invalid = true;
    return;
  }
  const existing = links.list.find((l) => l.url === url);
  if (existing) void links.update(existing.id, { projectId: project.id });
  else links.add({ url, projectId: project.id });
  draft = "";
  adding = false;
}
</script>

<ul class="flex flex-wrap gap-1.5" aria-label="Links">
  {#each list as link (link.id)}
    <li class="min-w-0">
      <ContextMenu>
        {#snippet menu()}
          <MenuItem icon={ExternalLink} label="Open" onSelect={() => window.open(link.url, "_blank", "noopener,noreferrer")} />
          <MenuItem icon={Pencil} label="Edit…" onSelect={() => (editing = link)} />
          <MenuItem icon={ImageIcon} label="Use its icon as the picture" onSelect={() => projects.setPicture(project.id, { site: link.url })} />
          <MenuSeparator />
          <MenuItem icon={Unlink} label="Remove from project" onSelect={() => links.update(link.id, { projectId: null })} />
          <MenuItem icon={Trash2} label="Delete link" danger onSelect={() => links.remove(link.id)} />
        {/snippet}
        <a href={link.url} target="_blank" rel="noopener noreferrer" class="{chip} pl-1.5">
          <SiteIcon url={link.url} class="size-4 touch:size-4" />
          <span class="truncate">{linkTitle(link)}</span>
        </a>
      </ContextMenu>
    </li>
  {/each}
  <li>
    <Popover bind:open={adding} class="w-80">
      {#snippet trigger({ props })}
        <button {...props} type="button" class="{chip} text-fg-muted hover:text-fg">
          <Plus class="size-4" strokeWidth={1.75} />{list.length ? "Link" : "Add a link"}
        </button>
      {/snippet}
      <form onsubmit={add} class="flex flex-col gap-1.5">
        <Input
          bind:value={draft}
          placeholder="Paste a link, such as its repository"
          aria-label="Link"
          aria-invalid={invalid}
          inputmode="url"
          autocomplete="off"
          spellcheck="false"
          enterkeyhint="done"
          autofocus
          oninput={() => (invalid = false)}
        />
        {#if invalid}<p class="text-sm text-danger">That doesn't look like a link.</p>{/if}
      </form>
    </Popover>
  </li>
</ul>

<LinkEditor bind:link={editing} />
