<script lang="ts">
import Copy from "@lucide/svelte/icons/copy";
import Ellipsis from "@lucide/svelte/icons/ellipsis";
import ExternalLink from "@lucide/svelte/icons/external-link";
import Pencil from "@lucide/svelte/icons/pencil";
import Trash from "@lucide/svelte/icons/trash-2";
import type { Link } from "#lib/api/types.ts";
import { cn } from "#lib/ui/cn.ts";
import { dueLabel, localDay } from "#lib/domain/dates.ts";
import { hostname, linkTitle } from "#lib/domain/links.ts";
import ContextMenu from "#lib/ui/ContextMenu.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import ListRow from "#lib/ui/ListRow.svelte";
import Menu from "#lib/ui/Menu.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import MenuSeparator from "#lib/ui/MenuSeparator.svelte";
import { projectHref } from "#lib/domain/projects.ts";
import ProjectMark from "#lib/features/projects/ProjectMark.svelte";
import { projects } from "#lib/stores/projects.svelte.ts";
import { tags } from "#lib/stores/tags.svelte.ts";
import Tag from "#lib/ui/Tag.svelte";
import SiteIcon from "./SiteIcon.svelte";
import { toasts } from "#lib/ui/toast.svelte.ts";

let {
  link,
  selected = false,
  today,
  onedit,
  ondelete,
  onopen,
  onselect,
}: {
  link: Link;
  selected?: boolean;
  today: string;
  onedit: () => void;
  ondelete: () => void;
  /** Opens the page from a menu or the keyboard. */
  onopen: () => void;
  /** The row was clicked (the link itself opens natively). */
  onselect: () => void;
} = $props();

let host = $derived(hostname(link.url));
let project = $derived(
  link.projectId ? projects.byId.get(link.projectId) : undefined,
);
let saved = $derived(dueLabel(localDay(new Date(link.createdAt)), today));
let menuOpen = $state(false);

async function copy() {
  try {
    await navigator.clipboard.writeText(link.url);
    toasts.show("Link copied");
  } catch {
    toasts.error("Couldn't copy the link");
  }
}
</script>

{#snippet items()}
  <MenuItem icon={ExternalLink} label="Open" shortcut="enter" onSelect={onopen} />
  <MenuItem icon={Copy} label="Copy link" onSelect={copy} />
  <MenuItem icon={Pencil} label="Edit" shortcut="e" onSelect={onedit} />
  <MenuSeparator />
  <MenuItem icon={Trash} label="Delete" shortcut="backspace" danger onSelect={ondelete} />
{/snippet}

<ContextMenu menu={items}>
  <ListRow href={link.url} external {selected} onclick={onselect}>
    {#snippet leading()}<SiteIcon url={link.url} />{/snippet}
    {linkTitle(link)}
    {#snippet meta()}
      <span class="shrink-0">{host}</span>
      {#if project}
        <a href={projectHref(project.id)} class="inline-flex min-w-0 shrink-0 items-center gap-1 hover:text-fg">
          <ProjectMark {project} class="size-3.5" /><span class="truncate">{project.title}</span>
        </a>
      {/if}
      {#if link.notes}<span class="min-w-0 truncate max-md:hidden">{link.notes}</span>{/if}
      {#each link.tagIds as id (id)}<Tag tag={tags.path(id)} />{/each}
    {/snippet}
    {#snippet trailing()}
      <!-- With a mouse, the actions button takes the date's place on hover,
           so the date stays flush with the column edge and nothing shifts. -->
      <span class="relative flex items-center gap-2">
        <span class={cn("tabular-nums", menuOpen ? "invisible" : "group-hover:invisible group-focus-within:invisible", "touch:visible")}>{saved}</span>
        <Menu bind:open={menuOpen}>
          {#snippet trigger({ props })}
            <IconButton
              {...props}
              icon={Ellipsis}
              label="Link actions"
              size="sm"
              class={cn(
                "absolute top-1/2 right-0 -translate-y-1/2 touch:static touch:translate-y-0",
                !menuOpen && "opacity-0 group-hover:opacity-100 group-focus-within:opacity-100 touch:opacity-100",
              )}
            />
          {/snippet}
          {@render items()}
        </Menu>
      </span>
    {/snippet}
  </ListRow>
</ContextMenu>
