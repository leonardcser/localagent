<script lang="ts">
import Check from "@lucide/svelte/icons/check";
import LinkIcon from "@lucide/svelte/icons/link";
import Plus from "@lucide/svelte/icons/plus";
import Search from "@lucide/svelte/icons/search";
import TagIcon from "@lucide/svelte/icons/tag";
import { onMount, tick } from "svelte";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import type { Link } from "#lib/api/types.ts";
import { localDay } from "#lib/domain/dates.ts";
import { extractUrl, matchesLink } from "#lib/domain/links.ts";
import { tagPath } from "#lib/domain/tags.ts";
import { provideNewItem } from "#lib/features/shell/shortcuts.svelte.ts";
import { links } from "#lib/stores/links.svelte.ts";
import { tags } from "#lib/stores/tags.svelte.ts";
import EmptyState from "#lib/ui/EmptyState.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import Input from "#lib/ui/Input.svelte";
import List from "#lib/ui/List.svelte";
import Menu from "#lib/ui/Menu.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import MenuSeparator from "#lib/ui/MenuSeparator.svelte";
import Page from "#lib/ui/Page.svelte";
import Skeleton from "#lib/ui/Skeleton.svelte";
import { toasts } from "#lib/ui/toast.svelte.ts";
import Toolbar from "#lib/ui/Toolbar.svelte";
import LinkEditor from "./LinkEditor.svelte";
import LinkRow from "./LinkRow.svelte";

let search = $state("");
let searching = $state(false);
let searchInput = $state<HTMLInputElement>();
let draft = $state("");
let draftInvalid = $state(false);
let addInput = $state<HTMLInputElement>();
let selectedId = $state("");
let editing = $state<Link | null>(null);
let today = $state(localDay());

/** The tag filter (a tag id) lives in the URL, so Back undoes it. */
let tag = $derived(page.url.searchParams.get("tag") ?? "");
/** The filter tag with the tags nested under it. */
let filtered = $derived(tag ? tags.subtree(tag) : null);
const pathOf = (id: string) => tags.path(id);
/** Tags in use on links, by path. */
let tagOptions = $derived(
  links.tagIds.toSorted((a, b) => pathOf(a).localeCompare(pathOf(b))),
);

let visible = $derived(
  links.list.filter(
    (l) =>
      (!filtered || l.tagIds.some((id) => filtered.has(id))) &&
      matchesLink(l, search, pathOf),
  ),
);

onMount(() => {
  void links.load();
  today = localDay();
});

// "n" focuses the add field.
onMount(() => provideNewItem("New link", () => addInput?.focus()));

function setTag(next: string) {
  const url = new URL(page.url.href);
  if (next) url.searchParams.set("tag", next);
  else url.searchParams.delete("tag");
  void goto(url, { reset: false });
}

function open(link: Link) {
  window.open(link.url, "_blank", "noopener,noreferrer");
}

/** Saves a URL and offers to name it. */
function save(url: string) {
  const created = links.add({ url });
  selectedId = created.id;
  toasts.show("Link saved", {
    action: {
      label: "Edit",
      // The server fills in the title after the save: edit the latest copy.
      run: () =>
        (editing = links.list.find((l) => l.id === created.id) ?? created),
    },
  });
}

async function submitDraft(e: Event) {
  e.preventDefault();
  if (!draft.trim()) return;
  const url = extractUrl(draft);
  if (!url) {
    draftInvalid = true;
    return;
  }
  draft = "";
  save(url);
}

function typing(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  return (
    !!el &&
    (el.isContentEditable ||
      ["INPUT", "TEXTAREA", "SELECT"].includes(el.tagName))
  );
}

/** Pasting a URL anywhere on the page (outside a field) saves it. */
function onpaste(e: ClipboardEvent) {
  if (typing(e.target) || editing) return;
  const url = extractUrl(e.clipboardData?.getData("text") ?? "");
  if (!url) return;
  e.preventDefault();
  save(url);
}

async function showSearch() {
  searching = true;
  await tick();
  searchInput?.focus();
}

function move(step: number) {
  if (visible.length === 0) return;
  const i = visible.findIndex((l) => l.id === selectedId);
  const next =
    i === -1
      ? step > 0
        ? 0
        : visible.length - 1
      : Math.min(visible.length - 1, Math.max(0, i + step));
  selectedId = visible[next].id;
  document
    .querySelector(`[data-link="${CSS.escape(selectedId)}"] [role=listitem]`)
    ?.scrollIntoView({ block: "nearest" });
}

function onkeydown(e: KeyboardEvent) {
  if (e.metaKey || e.ctrlKey || e.altKey || editing) return;
  if (typing(e.target)) {
    if (e.key === "Escape") {
      (e.target as HTMLElement).blur();
      if (e.target === searchInput && !search) searching = false;
    }
    return;
  }
  const selected = visible.find((l) => l.id === selectedId);
  switch (e.key) {
    case "/":
      e.preventDefault();
      void showSearch();
      return;
    case "j":
    case "ArrowDown":
      e.preventDefault();
      move(1);
      return;
    case "k":
    case "ArrowUp":
      e.preventDefault();
      move(-1);
      return;
    case "Escape":
      if (selectedId) selectedId = "";
      else if (search) {
        search = "";
        searching = false;
      }
      return;
  }
  if (!selected) return;
  switch (e.key) {
    case "Enter":
      e.preventDefault();
      open(selected);
      return;
    case "e":
      e.preventDefault();
      editing = selected;
      return;
    case "Backspace":
    case "Delete":
      e.preventDefault();
      move(1);
      if (selectedId === selected.id) selectedId = "";
      links.remove(selected.id);
      return;
  }
}

const tagLabel = (id: string) => tagPath(pathOf(id)).join(" / ");
</script>

<svelte:window {onkeydown} {onpaste} />

<Page title="Links" subtitle={links.loaded ? String(visible.length) : undefined} empty={links.loaded && !visible.length}>
  {#snippet actions()}
    <Toolbar label="Links">
      {#if searching || search}
        <Input
          bind:ref={searchInput}
          bind:value={search}
          icon={Search}
          placeholder="Search links"
          aria-label="Search links"
          class="w-44 md:w-56"
          onblur={() => {
            if (!search) searching = false;
          }}
        />
      {:else}
        <IconButton icon={Search} label="Search" shortcut="/" onclick={showSearch} />
      {/if}
      {#if tagOptions.length > 0}
        <Menu>
          {#snippet trigger({ props })}
            <IconButton {...props} icon={TagIcon} label={tag ? `Tag: ${tagLabel(tag)}` : "Filter by tag"} pressed={!!tag} />
          {/snippet}
          <MenuItem label="All links" icon={tag ? undefined : Check} onSelect={() => setTag("")} />
          <MenuSeparator />
          {#each tagOptions as t (t)}
            <MenuItem label={tagLabel(t)} icon={t === tag ? Check : undefined} onSelect={() => setTag(t)} />
          {/each}
        </Menu>
      {/if}
    </Toolbar>
  {/snippet}

  <form class="max-w-column px-gutter" onsubmit={submitDraft}>
    <Input
      bind:ref={addInput}
      bind:value={draft}
      icon={Plus}
      placeholder="Paste a link to save it"
      aria-label="Add a link"
      aria-invalid={draftInvalid}
      inputmode="url"
      autocomplete="off"
      spellcheck="false"
      enterkeyhint="done"
      oninput={() => (draftInvalid = false)}
    />
    {#if draftInvalid}
      <p class="mt-1.5 text-sm text-danger">That doesn't look like a link.</p>
    {/if}
  </form>

  {#if !links.loaded}
    <div class="flex flex-col gap-4 px-gutter" aria-hidden="true">
      {#each [64, 48, 56, 40] as w}
        <div class="flex items-center gap-3">
          <Skeleton class="size-5 shrink-0" />
          <div class="flex flex-1 flex-col gap-1.5">
            <Skeleton class="h-3.5" style="width:{w}%" />
            <Skeleton class="h-3 w-24" />
          </div>
        </div>
      {/each}
    </div>
  {:else if links.list.length === 0}
    <EmptyState
      icon={LinkIcon}
      title="Save links to read later"
      description="Paste a link anywhere on this page, or ask the agent to save one."
    />
  {:else if visible.length === 0}
    <EmptyState icon={Search} title="No matching links" description="Try another search or tag." />
  {:else}
    <List label="Links">
      {#each visible as link (link.id)}
        <div data-link={link.id} class="contents">
          <LinkRow
            {link}
            {today}
            selected={link.id === selectedId}
            onselect={() => (selectedId = link.id)}
            onopen={() => open(link)}
            onedit={() => (editing = link)}
            ondelete={() => links.remove(link.id)}
          />
        </div>
      {/each}
    </List>
  {/if}
</Page>

<LinkEditor bind:link={editing} />
