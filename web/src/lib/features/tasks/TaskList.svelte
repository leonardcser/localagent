<script lang="ts">
import Columns3 from "@lucide/svelte/icons/columns-3";
import Inbox from "@lucide/svelte/icons/inbox";
import Plus from "@lucide/svelte/icons/plus";
import Rows3 from "@lucide/svelte/icons/rows-3";
import Search from "@lucide/svelte/icons/search";
import Star from "@lucide/svelte/icons/star";
import type { TaskPatch } from "#lib/api/types.ts";
import {
  boardColumns,
  flatten,
  scopeGroups,
  searchScore,
  type TaskScope,
} from "#lib/domain/taskQuery.ts";
import {
  areasOf,
  defaultView,
  isDefaultView,
  matchesFilter,
  sortRules,
} from "#lib/domain/taskView.ts";
import { dueFields } from "#lib/domain/taskDates.ts";
import { clock } from "#lib/stores/clock.svelte.ts";
import { tags } from "#lib/stores/tags.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import EmptyState from "#lib/ui/EmptyState.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import Input from "#lib/ui/Input.svelte";
import Page from "#lib/ui/Page.svelte";
import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
import Toolbar from "#lib/ui/Toolbar.svelte";
import AddButton from "./AddButton.svelte";
import ListSkeleton from "./ListSkeleton.svelte";
import QuickAdd from "./QuickAdd.svelte";
import TaskBoard from "./TaskBoard.svelte";
import TaskGroups from "./TaskGroups.svelte";
import { taskUi } from "./taskUi.svelte.ts";
import ViewMenu from "./ViewMenu.svelte";
import { loadView, saveView } from "./viewStore.ts";

let { title, scope }: { title: string; scope: TaskScope } = $props();

let key = $derived("list" in scope ? scope.list : `area:${scope.area}`);
let logbook = $derived("list" in scope && scope.list === "logbook");

// List or board, remembered per list (a view preference, not a selection).
let view = $state<"list" | "board">("list");
$effect.pre(() => {
  view =
    localStorage.getItem(`tasks-view:${key}`) === "board" && !logbook
      ? "board"
      : "list";
});
$effect(() => {
  localStorage.setItem(`tasks-view:${key}`, view);
});

let options = $state({ ...defaultView });
$effect.pre(() => {
  options = loadView(key);
});
$effect(() => {
  saveView(key, options);
});
let rules = $derived(sortRules[options.sort]);
let filtered = $derived(
  tasks.all.filter((t) => matchesFilter(t, options, tags)),
);
let areas = $derived(
  "area" in scope
    ? []
    : areasOf(flatten(scopeGroups(tasks.all, scope, clock.today)), tags),
);

let search = $state("");
let searching = $state(false);
let searchEl = $state<HTMLInputElement>();
$effect.pre(() => {
  key;
  search = "";
  searching = false;
  taskUi.clear();
});

let groups = $derived.by(() => {
  const all = scopeGroups(filtered, scope, clock.today, {
    keep: tasks.lingering,
    rules,
    tags,
  });
  const q = search.trim();
  if (!q) return all;
  const pathOf = (id: string) => tags.path(id);
  return all
    .map((g) => ({
      ...g,
      tasks: g.tasks.filter((t) => searchScore(t, q, pathOf) > 0),
    }))
    .filter((g) => g.tasks.length);
});
let visible = $derived(flatten(groups));
let count = $derived(
  visible.filter(
    (t) => logbook || (t.status !== "done" && t.status !== "cancelled"),
  ).length,
);
let columns = $derived(
  view === "board" ? boardColumns(filtered, scope, clock.today, rules) : [],
);

let defaults = $derived.by((): TaskPatch => {
  if ("area" in scope) return { tagIds: [scope.area] };
  return scope.list === "today" ? dueFields(clock.today) : {};
});

function onkeydown(e: KeyboardEvent) {
  const el = e.target as HTMLElement;
  if (
    e.key !== "/" ||
    e.metaKey ||
    e.ctrlKey ||
    ["INPUT", "TEXTAREA"].includes(el.tagName)
  )
    return;
  if (el.closest("[role=dialog],[role=menu]")) return;
  e.preventDefault();
  searching = true;
  queueMicrotask(() => searchEl?.focus());
}

const empties = {
  today: {
    icon: Star,
    title: "All done for today",
    description: "Tasks due today show up here.",
  },
  inbox: {
    icon: Inbox,
    title: "Inbox zero",
    description: "New tasks without a date land here.",
  },
  anytime: {
    icon: Rows3,
    title: "No open tasks",
    description: "Add one above, or ask the agent.",
  },
  logbook: {
    icon: Rows3,
    title: "Nothing completed yet",
    description: "Completed tasks are kept here.",
  },
};
let empty = $derived(
  search || !isDefaultView(options)
    ? {
        icon: Search,
        title: "No matching tasks",
        description: search ? "Try another word." : "Try another filter.",
      }
    : "list" in scope
      ? empties[scope.list]
      : {
          icon: Rows3,
          title: "No open tasks here",
          description: "Add one above with this area's tag.",
        },
);
</script>

<svelte:window {onkeydown} />

<Page {title} subtitle={tasks.loaded && count ? String(count) : undefined} width={view === "board" ? "full" : "column"} empty={tasks.loaded && !visible.length} class="max-md:pb-24">
  {#snippet actions()}
    <Toolbar label="List actions">
      {#if searching || search}
        <Input
          bind:ref={searchEl}
          bind:value={search}
          icon={Search}
          placeholder="Search"
          aria-label="Search this list"
          class="w-40 md:w-52"
          onblur={() => (searching = false)}
          onkeydown={(e) => {
            if (e.key === "Escape") {
              search = "";
              e.currentTarget.blur();
            }
          }}
        />
      {:else}
        <IconButton icon={Search} label="Search" shortcut="/" onclick={() => { searching = true; queueMicrotask(() => searchEl?.focus()); }} />
      {/if}
      <ViewMenu bind:value={options} {areas} sorts={!logbook} />
      {#if !logbook}
        <SegmentedControl
          label="View"
          bind:value={view}
          options={[
            { value: "list", label: "List", icon: Rows3 },
            { value: "board", label: "Board", icon: Columns3 },
          ]}
          class="max-md:hidden"
        />
        <IconButton icon={Plus} label="New task" shortcut="n" variant="secondary" class="max-md:hidden" onclick={() => taskUi.newTask()} />
      {/if}
    </Toolbar>
  {/snippet}

  {#if !logbook}<div class={view === 'list' ? 'max-w-column' : ''}><QuickAdd {defaults} /></div>{/if}

  {#if !tasks.loaded}
    <ListSkeleton />
  {:else if view === "board"}
    <TaskBoard {columns} {rules} />
  {:else if !visible.length}
    <EmptyState icon={empty.icon} title={empty.title} description={empty.description} />
  {:else}
    <TaskGroups {groups} label={title} hideTag={"area" in scope ? scope.area : undefined} limit={logbook ? 150 : Infinity} reorderable={!logbook} {rules} />
  {/if}
</Page>

{#if !logbook}<AddButton />{/if}
