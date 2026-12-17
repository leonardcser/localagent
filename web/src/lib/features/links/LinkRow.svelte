<script lang="ts">
import Copy from "@lucide/svelte/icons/copy";
import ExternalLink from "@lucide/svelte/icons/external-link";
import Pencil from "@lucide/svelte/icons/pencil";
import Trash from "@lucide/svelte/icons/trash-2";
import type { Link } from "#lib/api/types.ts";
import { cn } from "#lib/ui/cn.ts";
import { dueLabel, localDay } from "#lib/domain/dates.ts";
import { hostname, linkTitle } from "#lib/domain/links.ts";
import ActionItems from "#lib/ui/ActionItems.svelte";
import ActionsButton from "#lib/ui/ActionsButton.svelte";
import ContextMenu from "#lib/ui/ContextMenu.svelte";
import ListRow from "#lib/ui/ListRow.svelte";
import { mouse } from "#lib/ui/mouse.ts";
import type { RowAction } from "#lib/ui/types.ts";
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

let actions = $derived<RowAction[]>([
  { label: "Open", icon: ExternalLink, shortcut: "enter", run: onopen },
  { label: "Copy link", icon: Copy, run: copy },
  { label: "Edit", icon: Pencil, shortcut: "e", run: onedit },
  {
    label: "Delete",
    icon: Trash,
    shortcut: "backspace",
    danger: true,
    run: ondelete,
  },
]);
</script>

{#snippet menu()}<ActionItems {actions} />{/snippet}
{#snippet badge()}<SiteIcon url={link.url} />{/snippet}

<ContextMenu {menu} disabled={!mouse.current}>
  <ListRow href={link.url} external {selected} onclick={onselect}>
    {#snippet leading()}<SiteIcon url={link.url} />{/snippet}
    {linkTitle(link)}
    {#snippet meta()}
      <span class="shrink-0">{host}</span>
      {#if project}
        <a href={projectHref(project.id)} class="inline-flex min-w-0 items-center gap-1 hover:text-fg">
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
        <span class={cn("tabular-nums", mouse.current && (menuOpen ? "invisible" : "group-hover:invisible group-focus-within:invisible"))}>{saved}</span>
        <ActionsButton
          name={linkTitle(link)}
          subtitle={host}
          leading={badge}
          {actions}
          bind:open={menuOpen}
          size="sm"
          class={mouse.current
            ? cn("absolute top-1/2 right-0 -translate-y-1/2", !menuOpen && "opacity-0 group-hover:opacity-100 group-focus-within:opacity-100")
            : "-mr-2"}
        />
      </span>
    {/snippet}
  </ListRow>
</ContextMenu>
