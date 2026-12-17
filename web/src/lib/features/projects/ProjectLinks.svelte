<script lang="ts">
import ExternalLink from "@lucide/svelte/icons/external-link";
import ImageIcon from "@lucide/svelte/icons/image";
import Pencil from "@lucide/svelte/icons/pencil";
import Plus from "@lucide/svelte/icons/plus";
import Trash2 from "@lucide/svelte/icons/trash-2";
import Unlink from "@lucide/svelte/icons/unlink";
import type { Link, Project } from "#lib/api/types.ts";
import { linkTitle } from "#lib/domain/links.ts";
import LinkEditor from "#lib/features/links/LinkEditor.svelte";
import SiteIcon from "#lib/features/links/SiteIcon.svelte";
import { links } from "#lib/stores/links.svelte.ts";
import { projects } from "#lib/stores/projects.svelte.ts";
import ContextMenu from "#lib/ui/ContextMenu.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import MenuSeparator from "#lib/ui/MenuSeparator.svelte";
import { projectUi } from "./projectUi.svelte.ts";

// A project's links as chips: its repository, its website, its docs. A chip
// opens the link; right click or a long press edits it.
let { project, list }: { project: Project; list: Link[] } = $props();

let editing = $state<Link | null>(null);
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
        <a href={link.url} target="_blank" rel="noopener noreferrer" class="inline-flex h-ctl-sm max-w-full items-center gap-1.5 rounded-full bg-fill pr-3 pl-2 text-sm text-fg transition-colors hover:bg-fill-strong sm:max-w-72">
          <SiteIcon url={link.url} class="size-4 touch:size-4" />
          <span class="truncate">{linkTitle(link)}</span>
        </a>
      </ContextMenu>
    </li>
  {/each}
  <li>
    <button type="button" aria-label="Add link" onclick={() => (projectUi.linking = project)}
      class="grid size-ctl-sm place-items-center rounded-full text-fg-subtle transition-colors hover:bg-fill hover:text-fg">
      <Plus class="size-4" strokeWidth={1.75} />
    </button>
  </li>
</ul>

<LinkEditor bind:link={editing} />
