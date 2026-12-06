<script lang="ts">
import ArrowLeft from "@lucide/svelte/icons/arrow-left";
import Bell from "@lucide/svelte/icons/bell";
import Calendar from "@lucide/svelte/icons/calendar";
import Check from "@lucide/svelte/icons/check";
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import CornerDownRight from "@lucide/svelte/icons/corner-down-right";
import Repeat from "@lucide/svelte/icons/repeat";
import TagIcon from "@lucide/svelte/icons/tag";
import X from "@lucide/svelte/icons/x";
import { onMount } from "svelte";
import { Select } from "bits-ui";
import type { Task } from "#lib/api/types.ts";
import { type TaskScope, tasks } from "#lib/stores/tasks.svelte.ts";
import TaskContextMenu from "./TaskContextMenu.svelte";
import DatePicker from "./DatePicker.svelte";
import RecurrencePicker from "./RecurrencePicker.svelte";
import Button from "#lib/ui/Button.svelte";
import DateChip from "#lib/ui/DateChip.svelte";
import EmptyState from "#lib/ui/EmptyState.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import Input from "#lib/ui/Input.svelte";
import Page from "#lib/ui/Page.svelte";
import Menu from "#lib/ui/Menu.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import Popover from "#lib/ui/Popover.svelte";
import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
import Skeleton from "#lib/ui/Skeleton.svelte";
import Tag from "#lib/ui/Tag.svelte";
import Toolbar from "#lib/ui/Toolbar.svelte";
import Ellipsis from "@lucide/svelte/icons/ellipsis";
import Trash2 from "@lucide/svelte/icons/trash-2";
import CircleCheck from "@lucide/svelte/icons/circle-check";
import ListFilter from "@lucide/svelte/icons/list-filter";
import Search from "@lucide/svelte/icons/search";
import Plus from "@lucide/svelte/icons/plus";

let { title, scope }: { title: string; scope: TaskScope } = $props();

let panelOpen = $state(false);
let panelMode = $state<"add" | "edit">("add");
let panelTitle = $state("");
let panelDescription = $state("");
let panelPriority = $state("");
let panelDue = $state("");
let panelTags = $state("");
let panelRecurrence = $state("");
let panelReminders = $state<string[]>([]);
let panelParentId = $state("");

let expandedParents = $state(new Set<string>());

let quickAddValue = $state("");

let showSearch = $state(false);

let draggingId = $state<string | null>(null);
let dragGhost: HTMLElement | null = null;
let dragOverTaskId = $state<string | null>(null);
let dragOverBefore = $state(true);

let swipeTaskId = $state<string | null>(null);
let swipeX = $state(0);
let swipeStartX = 0;
let swipeStartY = 0;
let swipeDirection: "horizontal" | "vertical" | null = null;
const SWIPE_THRESHOLD = 80;
const SWIPE_MAX = 120;

let filterOpen = $state(false);
let completedExpanded = $state(false);
let completingIds = $state(new Set<string>());

// Multi-select
let selectedIds = $state(new Set<string>());
let lastClickedId = $state<string | null>(null);

function handleTaskClick(task: Task, e: MouseEvent) {
  if (e.shiftKey && lastClickedId) {
    // Range select
    const list = tasks.topLevelFiltered;
    const lastIdx = list.findIndex((t) => t.id === lastClickedId);
    const curIdx = list.findIndex((t) => t.id === task.id);
    if (lastIdx >= 0 && curIdx >= 0) {
      const [from, to] =
        lastIdx < curIdx ? [lastIdx, curIdx] : [curIdx, lastIdx];
      const next = new Set(selectedIds);
      for (let i = from; i <= to; i++) next.add(list[i].id);
      selectedIds = next;
    }
  } else if (e.metaKey || e.ctrlKey) {
    // Toggle select
    const next = new Set(selectedIds);
    if (next.has(task.id)) next.delete(task.id);
    else next.add(task.id);
    selectedIds = next;
    lastClickedId = task.id;
  } else {
    // Normal click — open detail, clear selection
    selectedIds = new Set();
    lastClickedId = task.id;
    openDetail(task);
    return;
  }
}

function clearSelection() {
  selectedIds = new Set();
}

function getSelectedTasks(): Task[] {
  return tasks.tasks.filter((t) => selectedIds.has(t.id));
}

// Batch operations for multi-select context menu
async function batchSetDue(due: string | undefined) {
  const ids = [...selectedIds];
  selectedIds = new Set();
  await tasks.batchUpdate(ids, { due } as Partial<Task>);
}

async function batchSetPriority(priority: string) {
  const ids = [...selectedIds];
  selectedIds = new Set();
  await tasks.batchUpdate(ids, {
    flagged: priority === "high",
  } as Partial<Task>);
}

async function batchComplete() {
  const ids = [...selectedIds];
  // Animate all at once
  completingIds = new Set([...completingIds, ...ids]);
  selectedIds = new Set();
  await new Promise((r) => setTimeout(r, 400));
  completingIds = new Set([...completingIds].filter((x) => !ids.includes(x)));
  await tasks.batchComplete(ids);
}

async function batchDelete() {
  const ids = [...selectedIds];
  selectedIds = new Set();
  await tasks.batchDelete(ids);
}

async function animateComplete(id: string) {
  completingIds = new Set([...completingIds, id]);
  // Let the checkbox fill animation play, then slide out
  await new Promise((r) => setTimeout(r, 400));
  completingIds = new Set([...completingIds].filter((x) => x !== id));
  tasks.complete(id);
}

async function animateUncomplete(id: string) {
  await tasks.update(id, { status: "todo" });
}

onMount(async () => {
  await tasks.load();
  const selectParam = new URLSearchParams(window.location.search).get("select");
  if (selectParam) {
    const task = tasks.all.find((t) => t.id === selectParam);
    if (task) openDetail(task);
    const url = new URL(window.location.href);
    url.searchParams.delete("select");
    history.replaceState({}, "", url.toString());
  }
});

$effect(() => {
  // Track dependencies
  tasks.scope;
  tasks.search;
  // Auto-expand parents with visible subtasks
  const next = new Set<string>();
  for (const t of tasks.filtered) {
    if (t.parentId) next.add(t.parentId);
  }
  expandedParents = next;
});

function handleTouchStart(e: TouchEvent, id: string) {
  swipeTaskId = id;
  swipeX = 0;
  swipeDirection = null;
  swipeStartX = e.touches[0].clientX;
  swipeStartY = e.touches[0].clientY;
}

function handleTouchMove(e: TouchEvent) {
  if (!swipeTaskId) return;
  const dx = e.touches[0].clientX - swipeStartX;
  const dy = e.touches[0].clientY - swipeStartY;

  if (!swipeDirection) {
    if (Math.abs(dx) > 8 || Math.abs(dy) > 8) {
      swipeDirection = Math.abs(dx) > Math.abs(dy) ? "horizontal" : "vertical";
    }
    return;
  }

  if (swipeDirection === "vertical") return;

  e.preventDefault();
  swipeX = Math.max(0, Math.min(SWIPE_MAX, dx));
}

async function handleTouchEnd() {
  if (!swipeTaskId || swipeDirection !== "horizontal") {
    swipeTaskId = null;
    swipeX = 0;
    return;
  }

  const id = swipeTaskId;
  if (swipeX >= SWIPE_THRESHOLD) {
    swipeX = 0;
    swipeTaskId = null;
    await animateComplete(id);
  } else {
    swipeX = 0;
    swipeTaskId = null;
  }
}

function openAdd(parentId = "") {
  panelMode = "add";
  tasks.selectedId = "";
  panelTitle = "";
  panelDescription = "";
  panelPriority = "";
  panelDue = "";
  panelRecurrence = "";
  panelReminders = [];
  panelTags = "";
  panelParentId = parentId;
  panelOpen = true;
}

function openDetail(task: Task) {
  panelMode = "edit";
  tasks.selectedId = task.id;
  panelTitle = task.title;
  panelDescription = task.description ?? "";
  panelPriority = task.flagged ? "high" : "";
  panelDue = task.due ?? "";
  panelRecurrence = task.recurrence ?? "";
  panelReminders = task.reminders ?? [];
  panelTags = task.tags?.join(", ") ?? "";
  panelParentId = task.parentId ?? "";
  panelOpen = true;
}

function toggleExpand(id: string) {
  const next = new Set(expandedParents);
  if (next.has(id)) next.delete(id);
  else next.add(id);
  expandedParents = next;
}

function closePanel() {
  panelOpen = false;
}

function navigateTask(direction: -1 | 1) {
  // Build visible list: top-level + expanded subtasks
  const list: Task[] = [];
  for (const t of tasks.topLevelFiltered) {
    list.push(t);
    if (expandedParents.has(t.id)) {
      for (const sub of tasks.subtasksOf(t.id)) {
        list.push(sub);
      }
    }
  }
  if (list.length === 0) return;

  if (!panelOpen || panelMode !== "edit") {
    openDetail(list[0]);
    return;
  }

  const idx = list.findIndex((t) => t.id === tasks.selectedId);
  const next = idx + direction;
  if (next >= 0 && next < list.length) {
    openDetail(list[next]);
  }
}

function parseTags(raw: string): string[] | undefined {
  const tags = raw
    .split(",")
    .map((t) => t.trim())
    .filter(Boolean);
  return tags.length > 0 ? tags : undefined;
}

// Auto-save: update the task immediately when a field changes
async function autoSave(patch: Partial<Task>) {
  if (panelMode !== "edit" || !tasks.selectedId) return;
  await tasks.update(tasks.selectedId, patch);
}

// Debounced auto-save for text fields
let saveTimer: ReturnType<typeof setTimeout> | null = null;
function debouncedAutoSave(patch: Partial<Task>) {
  if (saveTimer) clearTimeout(saveTimer);
  saveTimer = setTimeout(() => autoSave(patch), 400);
}

let tagSuggestionOpen = $state(false);
let tagInputEl = $state<HTMLInputElement | null>(null);

let tagSuggestions = $derived.by(() => {
  if (!tagSuggestionOpen || !panelTags) return [];
  // Get the current tag being typed (after the last comma)
  const parts = panelTags.split(",");
  const current = parts[parts.length - 1].trim().toLowerCase();
  if (!current) return [];
  const existing = parts.slice(0, -1).map((t) => t.trim().toLowerCase());
  return tasks.allTags
    .filter(
      (t) =>
        t.toLowerCase().includes(current) &&
        !existing.includes(t.toLowerCase()),
    )
    .slice(0, 8);
});

function acceptTagSuggestion(tag: string) {
  const parts = panelTags
    .split(",")
    .map((t) => t.trim())
    .filter(Boolean);
  parts[parts.length - 1] = tag;
  panelTags = parts.join(", ") + ", ";
  tagSuggestionOpen = false;
  tagInputEl?.focus();
}

async function handleAddSubmit(e: SubmitEvent) {
  e.preventDefault();
  if (!panelTitle.trim()) return;

  const data: Partial<Task> = {
    title: panelTitle.trim(),
    description: panelDescription.trim() || undefined,
    flagged: panelPriority === "high",
    due: panelDue || undefined,
    recurrence: panelRecurrence || undefined,
    reminders: panelReminders.length > 0 ? panelReminders : undefined,
    tags: parseTags(panelTags),
    status: "todo",
    parentId: panelParentId || undefined,
  };

  await tasks.add(data);
  closePanel();
}

async function handleQuickAdd(e: KeyboardEvent) {
  if (e.key !== "Enter" || !quickAddValue.trim()) return;
  const scope = tasks.scope;
  await tasks.add({
    title: quickAddValue.trim(),
    status: "todo",
    due: "list" in scope && scope.list === "today" ? tasks.today : undefined,
    tags: "area" in scope ? [scope.area] : undefined,
  });
  quickAddValue = "";
}

async function handleDelete() {
  if (panelMode === "edit" && tasks.selectedId) {
    await tasks.remove(tasks.selectedId);
    closePanel();
  }
}

function priorityColor(p?: string): string {
  if (p === "high") return "bg-danger";
  if (p === "medium") return "bg-fg-muted";
  if (p === "low") return "bg-fg-subtle";
  return "";
}

function checkboxBorderColor(task: Task): string {
  if (task.status === "done") return checkboxDoneColor();
  return "border-fg-subtle text-transparent hover:text-fg-subtle";
}

function checkboxDoneColor(): string {
  return "border-transparent bg-fg-subtle text-bg";
}

function handleTaskDragOver(e: DragEvent, taskId: string) {
  e.preventDefault();
  if (e.dataTransfer) e.dataTransfer.dropEffect = "move";
  if (draggingId === taskId) return;
  dragOverTaskId = taskId;
  const el = e.currentTarget as HTMLElement;
  const rect = el.getBoundingClientRect();
  dragOverBefore = e.clientY < rect.top + rect.height / 2;
}

function handleTaskDragLeave(e: DragEvent, taskId: string) {
  const target = e.currentTarget as HTMLElement;
  const related = e.relatedTarget as Node | null;
  if (related && target.contains(related)) return;
  if (dragOverTaskId === taskId) dragOverTaskId = null;
}

async function handleListDrop(e: DragEvent, targetId: string, list: Task[]) {
  e.preventDefault();
  e.stopPropagation();
  const id = e.dataTransfer?.getData("text/plain");
  const before = dragOverBefore;
  dragOverTaskId = null;
  draggingId = null;
  if (dragGhost) {
    dragGhost.remove();
    dragGhost = null;
  }

  if (!id || id === targetId) return;

  const listWithoutDragging = list.filter((t) => t.id !== id);
  const targetIdx = listWithoutDragging.findIndex((t) => t.id === targetId);
  if (targetIdx === -1) return;

  let newOrder: number;
  if (before) {
    const prev = targetIdx > 0 ? listWithoutDragging[targetIdx - 1] : null;
    const tgt = listWithoutDragging[targetIdx];
    newOrder = prev ? (prev.order + tgt.order) / 2 : tgt.order - 1;
  } else {
    const next =
      targetIdx < listWithoutDragging.length - 1
        ? listWithoutDragging[targetIdx + 1]
        : null;
    const tgt = listWithoutDragging[targetIdx];
    newOrder = next ? (tgt.order + next.order) / 2 : tgt.order + 1;
  }

  await tasks.reorder(id, newOrder);
}

function handleDragStart(e: DragEvent, id: string) {
  if (!e.dataTransfer) return;
  e.dataTransfer.setData("text/plain", id);
  e.dataTransfer.effectAllowed = "move";
  // If dragging a selected task, drag all selected; otherwise just this one
  if (!selectedIds.has(id)) {
    selectedIds = new Set();
  }
  draggingId = id;

  const el = e.currentTarget as HTMLElement;
  const rect = el.getBoundingClientRect();

  const ghost = el.cloneNode(true) as HTMLElement;
  ghost.style.position = "fixed";
  ghost.style.top = "-9999px";
  ghost.style.left = "-9999px";
  ghost.style.width = `${rect.width}px`;
  ghost.style.transform = "scale(1.02)";
  ghost.style.opacity = "0.92";
  ghost.style.pointerEvents = "none";
  ghost.style.boxShadow = "0 8px 24px rgba(0,0,0,0.25)";
  ghost.style.borderRadius = "8px";
  ghost.style.border = "1px solid var(--color-border-strong)";
  ghost.style.borderLeft = "2px solid transparent";
  document.body.appendChild(ghost);
  dragGhost = ghost;

  const offsetX = e.clientX - rect.left;
  const offsetY = e.clientY - rect.top;
  e.dataTransfer.setDragImage(ghost, offsetX, offsetY);
}

function handleDragEnd() {
  draggingId = null;
  if (dragGhost) {
    dragGhost.remove();
    dragGhost = null;
  }
}

function isInputFocused(e: KeyboardEvent): boolean {
  const tag = (e.target as HTMLElement)?.tagName;
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT";
}

function handleKeydown(e: KeyboardEvent) {
  if (e.key === "Escape") {
    if (selectedIds.size > 0) {
      clearSelection();
      return;
    }
    if (panelOpen) {
      closePanel();
      return;
    }
    if (showSearch) {
      showSearch = false;
      tasks.search = "";
      return;
    }
  }

  if (isInputFocused(e) || e.metaKey || e.ctrlKey || e.altKey) return;

  if (e.key === "/" && !showSearch) {
    e.preventDefault();
    showSearch = true;
    return;
  }

  if (e.key === "ArrowDown" || e.key === "j") {
    e.preventDefault();
    navigateTask(1);
    return;
  }
  if (e.key === "ArrowUp" || e.key === "k") {
    e.preventDefault();
    navigateTask(-1);
    return;
  }
}

const priorityOptions = [
  { value: "", label: "None" },
  { value: "low", label: "Low" },
  { value: "medium", label: "Medium" },
  { value: "high", label: "High" },
];

// The route decides which tasks this view lists.
$effect.pre(() => {
  tasks.scope = scope;
  tasks.search = "";
  selectedIds = new Set();
});
</script>


{#snippet selectIndicator(selected: boolean)}
  <span
    class="flex h-3.5 w-3.5 items-center justify-center rounded-full border border-border-strong {selected ? 'bg-accent border-accent' : ''}"
  >
    {#if selected}
      <Check class="size-[8px] text-white" strokeWidth={1.75} />
    {/if}
  </span>
{/snippet}

{#snippet detailPanel(mobile: boolean)}
  {@const sz = mobile ? "text-base" : "text-sm"}
  {@const szLabel = mobile ? "text-base" : "text-sm"}
  {@const gap = mobile ? "gap-3" : "gap-2"}
  {@const iconSz = mobile ? "16" : "13"}
  {@const py = mobile ? "py-3" : "py-2.5"}

  <div class="flex flex-1 flex-col overflow-y-auto p-4">
    <input
      type="text"
      bind:value={panelTitle}
      placeholder="Task title"
      class="shrink-0 bg-transparent {mobile ? 'text-lg font-semibold' : 'text-lg font-medium'} text-fg placeholder:text-fg-subtle outline-none"
      oninput={() => {
        if (panelTitle.trim()) debouncedAutoSave({ title: panelTitle.trim() });
      }}
    />

    <textarea
      bind:value={panelDescription}
      placeholder="Add notes..."
      class="mt-3 min-h-[4rem] flex-1 resize-none bg-transparent {mobile ? 'text-base' : 'text-base'} text-fg-muted placeholder:text-fg-subtle outline-none"
      oninput={() => debouncedAutoSave({ description: panelDescription.trim() } as Partial<Task>)}
    ></textarea>

    <div class="mt-4 flex shrink-0 flex-col gap-0 border-t border-border pt-2">
      <!-- Priority -->
      <div class="flex items-center justify-between {py} border-b border-border/50">
        <span class="flex items-center {gap} {szLabel} text-fg-muted">
          <svg width={iconSz} height={iconSz} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class="text-fg-subtle">
            <path d="M4 15s1-1 4-1 5 2 8 2 4-1 4-1V3s-1 1-4 1-5-2-8-2-4 1-4 1z" />
            <line x1="4" y1="22" x2="4" y2="15" />
          </svg>
          Priority
        </span>
        <Select.Root
          type="single"
          value={panelPriority}
          onValueChange={(v) => {
            panelPriority = v;
            autoSave({ flagged: v === "high" } as Partial<Task>);
          }}
        >
          <Select.Trigger
            class="flex items-center gap-1.5 rounded-lg border border-border bg-fill px-2 py-1 {sz} text-fg outline-none hover:border-border-strong focus:border-accent"
          >
            <span class="flex items-center gap-1.5">
              {#if panelPriority}
                <span class="h-2 w-2 rounded-full {priorityColor(panelPriority)}"></span>
              {/if}
              {priorityOptions.find((p) => p.value === panelPriority)?.label ?? "None"}
            </span>
            <ChevronDown class="size-[11px] text-fg-subtle" strokeWidth={1.75} />
          </Select.Trigger>
          <Select.Portal>
            <Select.Content
              class="z-50 min-w-32 rounded-lg border border-border bg-raised p-1 shadow-float"
              sideOffset={4}
            >
              <Select.Viewport>
                {#each priorityOptions as opt}
                  <Select.Item
                    value={opt.value}
                    label={opt.label}
                    class="flex cursor-pointer items-center gap-2 rounded-md px-2.5 py-1.5 {sz} text-fg-muted outline-none data-[highlighted]:bg-hover data-[highlighted]:text-fg"
                  >
                    {#snippet children({ selected })}
                      {@render selectIndicator(selected)}
                      <span class="flex items-center gap-1.5">
                        {#if opt.value}
                          <span class="h-2 w-2 rounded-full {priorityColor(opt.value)}"></span>
                        {/if}
                        {opt.label}
                      </span>
                    {/snippet}
                  </Select.Item>
                {/each}
              </Select.Viewport>
            </Select.Content>
          </Select.Portal>
        </Select.Root>
      </div>

      <!-- Due Date -->
      <div class="flex items-center justify-between {py} border-b border-border/50">
        <span class="flex items-center {gap} {szLabel} text-fg-muted">
          <Calendar class="size-icon text-fg-subtle" strokeWidth={1.75} />
          Due Date
        </span>
        <DatePicker
          value={panelDue}
          onchange={(v) => {
            panelDue = v;
            autoSave({ due: v || "" } as Partial<Task>);
          }}
        />
      </div>

      <!-- Reminders -->
      {#if panelDue}
      <div class="flex items-center justify-between {py} border-b border-border/50">
        <span class="flex items-center {gap} {szLabel} text-fg-muted">
          <Bell class="size-icon text-fg-subtle" strokeWidth={1.75} />
          Reminders
        </span>
        <div class="flex flex-wrap justify-end gap-1">
          {#each [{ key: "0", label: "At due" }, { key: "15m", label: "15m" }, { key: "30m", label: "30m" }, { key: "1h", label: "1h" }, { key: "2h", label: "2h" }, { key: "1d", label: "1d" }, { key: "2d", label: "2d" }, { key: "1w", label: "1w" }] as opt}
            {@const active = panelReminders.includes(opt.key)}
            {@const isTimeBased = !["0", "1d", "2d", "1w"].includes(opt.key)}
            {@const hasTime = panelDue.includes("T")}
            {#if !isTimeBased || hasTime}
              <button
                type="button"
                class="rounded-md border px-1.5 py-0.5 text-xs font-medium transition-colors
                  {active
                    ? 'border-accent bg-accent/15 text-accent'
                    : 'border-border bg-fill text-fg-subtle hover:border-border-strong hover:text-fg-muted'}"
                onclick={() => {
                  if (active) {
                    panelReminders = panelReminders.filter((r) => r !== opt.key);
                  } else {
                    panelReminders = [...panelReminders, opt.key];
                  }
                  autoSave({ reminders: panelReminders } as Partial<Task>);
                }}
              >
                {opt.label}
              </button>
            {/if}
          {/each}
        </div>
      </div>
      {/if}

      <!-- Recurrence -->
      <div class="flex items-center justify-between {py} border-b border-border/50">
        <span class="flex items-center {gap} {szLabel} text-fg-muted">
          <Repeat class="size-icon text-fg-subtle" strokeWidth={1.75} />
          Repeat
        </span>
        <RecurrencePicker
          value={panelRecurrence}
          onchange={(v) => {
            panelRecurrence = v;
            autoSave({ recurrence: v || "" } as Partial<Task>);
          }}
        />
      </div>

      <!-- Tags -->
      <div class="flex items-center justify-between {py} border-b border-border/50">
        <span class="flex items-center {gap} {szLabel} text-fg-muted">
          <TagIcon class="size-icon text-fg-subtle" strokeWidth={1.75} />
          Tags
        </span>
        <div class="relative {mobile ? 'w-40' : 'w-36'}">
          <input
            bind:this={tagInputEl}
            type="text"
            bind:value={panelTags}
            placeholder="work, personal"
            class="w-full rounded-lg border border-border bg-fill px-2 py-1 {sz} text-fg placeholder:text-fg-subtle outline-none focus:border-accent"
            onfocus={() => (tagSuggestionOpen = true)}
            oninput={() => (tagSuggestionOpen = true)}
            onblur={() => {
              setTimeout(() => (tagSuggestionOpen = false), 150);
              const tags = parseTags(panelTags);
              autoSave({ tags: tags ?? [] } as Partial<Task>);
            }}
          />
          {#if tagSuggestions.length > 0}
            <div class="absolute left-0 right-0 top-full z-50 mt-1 max-h-32 overflow-y-auto rounded-lg border border-border bg-raised shadow-float">
              {#each tagSuggestions as suggestion}
                <button
                  type="button"
                  class="w-full px-2 py-1.5 text-left text-sm text-fg hover:bg-hover"
                  onmousedown={(e) => {
                    e.preventDefault();
                    acceptTagSuggestion(suggestion);
                  }}
                >
                  {suggestion}
                </button>
              {/each}
            </div>
          {/if}
        </div>
      </div>

      <!-- Parent -->
      <div class="flex items-center justify-between {py}">
        <span class="flex items-center {gap} {szLabel} text-fg-muted">
          <CornerDownRight class="size-icon text-fg-subtle" strokeWidth={1.75} />
          Parent
        </span>
        <Select.Root
          type="single"
          value={panelParentId}
          onValueChange={(v) => {
            panelParentId = v;
            autoSave({ parentId: v || "" } as Partial<Task>);
          }}
        >
          <Select.Trigger
            class="{mobile ? 'w-40' : 'w-36'} flex items-center gap-1.5 truncate rounded-lg border border-border bg-fill px-2 py-1 {sz} text-fg outline-none hover:border-border-strong focus:border-accent"
          >
            <span class="flex-1 truncate text-left">
              {#if panelParentId}
                {tasks.tasks.find((t) => t.id === panelParentId)?.title ?? "None"}
              {:else}
                None
              {/if}
            </span>
            <ChevronDown class="size-[11px] shrink-0 text-fg-subtle" strokeWidth={1.75} />
          </Select.Trigger>
          <Select.Portal>
            <Select.Content
              class="z-50 max-h-48 min-w-40 rounded-lg border border-border bg-raised p-1 shadow-float"
              sideOffset={4}
            >
              <Select.Viewport class="max-h-44 overflow-y-auto">
                <Select.Item
                  value=""
                  label="None"
                  class="flex cursor-pointer items-center gap-2 rounded-md px-2.5 py-1.5 {sz} text-fg-muted outline-none data-[highlighted]:bg-hover data-[highlighted]:text-fg"
                >
                  {#snippet children({ selected })}
                    {@render selectIndicator(selected)}
                    None
                  {/snippet}
                </Select.Item>
                {#each tasks.tasks.filter((t) => t.id !== tasks.selectedId && !t.parentId) as t}
                  <Select.Item
                    value={t.id}
                    label={t.title}
                    class="flex cursor-pointer items-center gap-2 rounded-md px-2.5 py-1.5 {sz} text-fg-muted outline-none data-[highlighted]:bg-hover data-[highlighted]:text-fg"
                  >
                    {#snippet children({ selected })}
                      {@render selectIndicator(selected)}
                      <span class="truncate">{t.title}</span>
                    {/snippet}
                  </Select.Item>
                {/each}
              </Select.Viewport>
            </Select.Content>
          </Select.Portal>
        </Select.Root>
      </div>
    </div>

    <!-- Subtasks section (edit mode only) -->
    {#if panelMode === "edit" && tasks.selectedId}
      {@const panelSubtasks = tasks.subtasksOf(tasks.selectedId)}
      {#if panelSubtasks.length > 0}
        <div class="flex flex-col gap-1 border-t border-border pt-3">
          <span class="text-xs font-semibold uppercase tracking-widest text-fg-subtle">Subtasks</span>
          {#each panelSubtasks as sub}
            <button
              onclick={() => openDetail(sub)}
              class="flex items-center {gap} rounded-lg px-2 {mobile ? 'py-2' : 'py-1.5'} text-left transition-colors hover:bg-hover"
            >
              <span
                role="checkbox"
                tabindex="-1"
                aria-checked={sub.status === "done"}
                onclick={(e) => { e.stopPropagation(); sub.status === "done" ? animateUncomplete(sub.id) : animateComplete(sub.id); }}
                onkeydown={(e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); e.stopPropagation(); sub.status === "done" ? animateUncomplete(sub.id) : animateComplete(sub.id); } }}
                class="flex h-4 w-4 shrink-0 items-center justify-center rounded-full border-[1.5px] transition-all duration-200
                  {completingIds.has(sub.id) ? 'border-transparent bg-accent text-accent-fg scale-110' : sub.status === 'done' ? checkboxDoneColor() : checkboxBorderColor(sub)}"
              >
                <Check class="size-[9px]" strokeWidth={1.75} />
              </span>
              <span class="truncate transition-colors duration-200 {mobile ? 'text-base' : 'text-sm'} {completingIds.has(sub.id) || sub.status === 'done' ? 'text-fg-subtle line-through' : 'text-fg'}">
                {sub.title}
              </span>
            </button>
          {/each}
        </div>
      {/if}
      <button
        type="button"
        onclick={() => openAdd(tasks.selectedId)}
        class="flex items-center {mobile ? 'gap-2 text-base' : 'gap-1.5 text-sm'} text-fg-subtle hover:text-accent transition-colors"
      >
        <Plus class="size-icon" strokeWidth={1.75} />
        Add subtask
      </button>
    {/if}
  </div>
{/snippet}

<svelte:window onkeydown={handleKeydown} />

<div class="flex h-full">
  <div class="min-w-0 flex-1">
    <Page {title} subtitle={tasks.loaded ? String(tasks.filtered.length) : undefined}>
      {#snippet actions()}
        <Toolbar label="Task actions">
          {#if showSearch}
            <!-- svelte-ignore a11y_autofocus -->
            <Input
              icon={Search}
              bind:value={tasks.search}
              placeholder="Search tasks"
              aria-label="Search tasks"
              class="w-44 md:w-56"
              autofocus
              onblur={() => {
                if (!tasks.search) showSearch = false;
              }}
            />
          {:else}
            <IconButton icon={Search} label="Search" shortcut="/" onclick={() => (showSearch = true)} />
          {/if}
          <Popover bind:open={filterOpen} align="end" class="w-64 p-3">
            {#snippet trigger({ props })}
              <IconButton {...props} icon={ListFilter} label="Filter" pressed={tasks.hasActiveFilters} />
            {/snippet}
            <p class="mb-2 text-sm font-medium text-fg-muted">Priority</p>
            <SegmentedControl
              label="Priority"
              size="sm"
              class="w-full"
              bind:value={tasks.filterPriority}
              options={[
                { value: "", label: "Any" },
                { value: "high", label: "High" },
                { value: "medium", label: "Medium" },
                { value: "low", label: "Low" },
              ]}
            />
          </Popover>
          <Button variant="primary" icon={Plus} class="max-md:hidden" onclick={() => openAdd()}>New task</Button>
        </Toolbar>
      {/snippet}
      {#if !tasks.loaded}
        <div class="flex flex-col gap-3 px-gutter pt-4">
          {#each [72, 56, 64, 48] as w}<Skeleton class="h-4" style="width:{w}%" />{/each}
        </div>
      {:else}
        <div>
          <!-- Quick add -->
          <div class="border-b border-border px-4 py-2 md:px-5">
            <div class="flex items-center gap-2.5">
              <div class="flex h-4.5 w-4.5 shrink-0 items-center justify-center rounded-full border border-dashed border-fg-subtle/40 text-fg-subtle/40">
                <Plus class="size-[10px]" strokeWidth={1.75} />
              </div>
              <input
                type="text"
                placeholder="Add a task..."
                bind:value={quickAddValue}
                onkeydown={handleQuickAdd}
                class="flex-1 bg-transparent text-base text-fg placeholder:text-fg-subtle/60 outline-none"
              />
            </div>
          </div>

          {#if tasks.filtered.length === 0 && tasks.completedFiltered.length === 0}
            <EmptyState
              icon={tasks.search ? Search : CircleCheck}
              title={tasks.search ? "No matching tasks" : "Nothing here"}
              description={tasks.search ? "Try a different search." : "Add a task above, or ask the agent."}
            />
          {:else}
            <div class="flex flex-col">
              {#each tasks.topLevelFiltered as task (task.id)}
                {@const subtasks = tasks.subtasksOf(task.id)}
                {@const hasChildren = subtasks.length > 0}
                {@const isExpanded = expandedParents.has(task.id)}
                {@const isCompleting = completingIds.has(task.id)}
                {@const isSelected = selectedIds.has(task.id)}
                <div role="listitem"
                  class="relative overflow-hidden transition-all duration-300 {draggingId === task.id ? 'opacity-40' : ''} {isCompleting ? 'max-h-0 opacity-0 scale-y-95' : 'max-h-40'}"
                  draggable="true"
                  ondragstart={(e) => handleDragStart(e, task.id)}
                  ondragend={handleDragEnd}
                  ondragover={(e) => handleTaskDragOver(e, task.id)}
                  ondragleave={(e) => handleTaskDragLeave(e, task.id)}
                  ondrop={(e) => handleListDrop(e, task.id, tasks.topLevelFiltered)}
                >
                  {#if dragOverTaskId === task.id && draggingId !== task.id}
                    <div class="pointer-events-none absolute inset-x-0 z-10 h-0.5 bg-accent {dragOverBefore ? 'top-0' : 'bottom-0'}"></div>
                  {/if}
                  {#if swipeTaskId === task.id && swipeX > 0}
                    <div class="absolute inset-0 flex items-center bg-success/15 px-4 text-success">
                      <Check class="size-[16px]" strokeWidth={1.75} />
                      <span class="ml-2 text-sm font-medium">Done</span>
                    </div>
                  {/if}

                  <TaskContextMenu
                    {task}
                    onAddSubtask={openAdd}
                    selectedCount={isSelected ? selectedIds.size : 0}
                    onBatchDue={batchSetDue}
                    onBatchPriority={batchSetPriority}
                    onBatchComplete={batchComplete}
                    onBatchDelete={batchDelete}
                  >
                    <button
                      class="relative flex w-full items-center gap-3 bg-bg px-4 py-2.5 text-left transition-colors duration-75 md:px-5
                        {isSelected ? 'bg-hover' : panelOpen && tasks.selectedId === task.id ? 'bg-accent/5' : 'hover:bg-hover'}"
                      style={swipeTaskId === task.id && swipeX !== 0 ? `transform: translateX(${swipeX}px)` : ""}
                      onclick={(e) => handleTaskClick(task, e)}
                      ontouchstart={(e) => handleTouchStart(e, task.id)}
                      ontouchmove={handleTouchMove}
                      ontouchend={handleTouchEnd}
                    >
                      <span
                        role="checkbox"
                        tabindex="-1"
                        aria-checked={task.status === "done"}
                        onclick={(e) => {
                          e.stopPropagation();
                          task.status === "done"
                            ? animateUncomplete(task.id)
                            : animateComplete(task.id);
                        }}
                        onkeydown={(e) => {
                          if (e.key === "Enter" || e.key === " ") {
                            e.preventDefault();
                            e.stopPropagation();
                            task.status === "done"
                              ? animateUncomplete(task.id)
                              : animateComplete(task.id);
                          }
                        }}
                        class="flex h-4 w-4 shrink-0 items-center justify-center rounded-full border-[1.5px] transition-all duration-200
                          {isCompleting ? 'border-transparent bg-accent text-accent-fg scale-110' : task.status === 'done' ? checkboxDoneColor() : checkboxBorderColor(task)}"
                      >
                        <Check class="size-[9px]" strokeWidth={1.75} />
                      </span>

                      <span class="flex min-w-0 flex-1 flex-col gap-0.5">
                        <span class="flex items-center gap-1.5">
                          <span
                            class="truncate text-base transition-colors duration-200 {isCompleting || task.status === 'done' ? 'text-fg-subtle line-through' : 'text-fg'}"
                          >
                            {task.title}
                          </span>
                        </span>
                        {#if task.description}
                          <span class="truncate text-sm text-fg-subtle">{task.description}</span>
                        {/if}
                        <span class="flex items-center gap-2 mt-0.5">
                          {#if task.due}
                            <DateChip due={task.due} done={task.status === "done"} />
                          {/if}
                          {#if task.tags && task.tags.length > 0}
                            {#each task.tags as tag}
                              <Tag {tag} />
                            {/each}
                          {/if}
                        </span>
                      </span>

                      {#if hasChildren}
                        <span
                          role="button"
                          tabindex="-1"
                          onclick={(e) => { e.stopPropagation(); toggleExpand(task.id); }}
                          onkeydown={(e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); e.stopPropagation(); toggleExpand(task.id); } }}
                          class="flex h-5 shrink-0 items-center justify-center rounded text-fg-subtle hover:text-fg-muted"
                        >
                          <span class="flex items-center gap-1">
                            <span class="text-xs text-fg-subtle tabular-nums">
                              {subtasks.filter((s) => s.status === "done").length}/{subtasks.length}
                            </span>
                            <ChevronDown class="size-3 transition-transform {isExpanded ? '' : '-rotate-90'}" strokeWidth={1.75} />
                          </span>
                        </span>
                      {/if}
                    </button>
                  </TaskContextMenu>
                </div>

                <!-- Subtasks -->
                {#if hasChildren && isExpanded}
                  {@const sortedSubtasks = subtasks}
                  {#each sortedSubtasks as sub (sub.id)}
                    {@const isSubCompleting = completingIds.has(sub.id)}
                    <div role="listitem"
                      class="relative overflow-hidden transition-all duration-300 {draggingId === sub.id ? 'opacity-40' : ''} {isSubCompleting ? 'max-h-0 opacity-0 scale-y-95' : 'max-h-40'}"
                      draggable="true"
                      ondragstart={(e) => handleDragStart(e, sub.id)}
                      ondragend={handleDragEnd}
                      ondragover={(e) => handleTaskDragOver(e, sub.id)}
                      ondragleave={(e) => handleTaskDragLeave(e, sub.id)}
                      ondrop={(e) => handleListDrop(e, sub.id, sortedSubtasks)}
                    >
                      {#if dragOverTaskId === sub.id && draggingId !== sub.id}
                        <div class="pointer-events-none absolute inset-x-0 z-10 h-0.5 bg-accent {dragOverBefore ? 'top-0' : 'bottom-0'}"></div>
                      {/if}
                      {#if swipeTaskId === sub.id && swipeX > 0}
                        <div class="absolute inset-0 flex items-center bg-success/15 px-4 text-success">
                          <Check class="size-[16px]" strokeWidth={1.75} />
                          <span class="ml-2 text-sm font-medium">Done</span>
                        </div>
                      {/if}

                      <TaskContextMenu task={sub} >
                        <button
                          class="relative flex w-full items-center gap-3 bg-bg pl-10 pr-4 py-2 text-left transition-colors duration-75 md:pl-12 md:pr-5
                            {panelOpen && tasks.selectedId === sub.id ? 'bg-accent/5' : 'hover:bg-hover'}"
                          style={swipeTaskId === sub.id && swipeX !== 0 ? `transform: translateX(${swipeX}px)` : ""}
                          onclick={() => openDetail(sub)}
                          ontouchstart={(e) => handleTouchStart(e, sub.id)}
                          ontouchmove={handleTouchMove}
                          ontouchend={handleTouchEnd}
                        >
                          <CornerDownRight class="size-[11px] shrink-0 text-fg-subtle/40" strokeWidth={1.75} />
                          <span
                            role="checkbox"
                            tabindex="-1"
                            aria-checked={sub.status === "done"}
                            onclick={(e) => {
                              e.stopPropagation();
                              sub.status === "done"
                                ? animateUncomplete(sub.id)
                                : animateComplete(sub.id);
                            }}
                            onkeydown={(e) => {
                              if (e.key === "Enter" || e.key === " ") {
                                e.preventDefault();
                                e.stopPropagation();
                                sub.status === "done"
                                  ? animateUncomplete(sub.id)
                                  : animateComplete(sub.id);
                              }
                            }}
                            class="flex h-4 w-4 shrink-0 items-center justify-center rounded-full border-[1.5px] transition-all duration-200
                              {isSubCompleting ? 'border-transparent bg-accent text-accent-fg scale-110' : sub.status === 'done' ? checkboxDoneColor() : checkboxBorderColor(sub)}"
                          >
                            <Check class="size-[9px]" strokeWidth={1.75} />
                          </span>

                          <span class="flex min-w-0 flex-1 flex-col gap-0.5">
                            <span class="flex items-center gap-1.5">
                              <span
                                class="truncate text-sm transition-colors duration-200 {isSubCompleting || sub.status === 'done' ? 'text-fg-subtle line-through' : 'text-fg'}"
                              >
                                {sub.title}
                              </span>
                            </span>
                            <span class="flex items-center gap-2">
                              {#if sub.due}
                                <DateChip due={sub.due} done={sub.status === "done"} />
                              {/if}
                            </span>
                          </span>
                        </button>
                      </TaskContextMenu>
                    </div>
                  {/each}
                  <!-- Add subtask row -->
                  <button
                    onclick={() => openAdd(task.id)}
                    class="flex w-full items-center gap-3 pl-10 pr-4 py-1.5 text-left text-sm text-fg-subtle hover:text-fg-muted transition-colors md:pl-12 md:pr-5"
                  >
                    <CornerDownRight class="size-[10px] text-fg-subtle/30" strokeWidth={1.75} />
                    <Plus class="size-[10px]" strokeWidth={1.75} />
                    <span>Add subtask</span>
                  </button>
                {/if}
              {/each}
            </div>

            <!-- Completed section -->
            {#if tasks.completedFiltered.length > 0}
              <div class="border-t border-border">
                <button
                  onclick={() => (completedExpanded = !completedExpanded)}
                  class="flex w-full items-center gap-2 px-4 py-2.5 text-left transition-colors hover:bg-hover md:px-5"
                >
                  <ChevronRight class="size-[13px] text-fg-subtle transition-transform {completedExpanded ? 'rotate-90' : ''}" strokeWidth={1.75} />
                  <Check class="size-[13px] text-fg-subtle" strokeWidth={1.75} />
                  <span class="text-base font-medium text-fg-muted">Completed</span>
                  <span class="text-xs tabular-nums text-fg-subtle">{tasks.completedFiltered.length}</span>
                </button>

                {#if completedExpanded}
                  <div class="flex flex-col">
                    {#each tasks.topLevelCompletedFiltered as task (task.id)}
                      {@const subtasks = tasks.subtasksOf(task.id)}
                      {@const hasChildren = subtasks.length > 0}
                      {@const isExpanded = expandedParents.has(task.id)}
                      <div role="listitem">
                        <TaskContextMenu {task} onAddSubtask={openAdd}>
                          <button
                            class="relative flex w-full items-center gap-3 bg-bg px-4 py-2 text-left transition-colors duration-75 md:px-5
                              {panelOpen && tasks.selectedId === task.id ? 'bg-accent/5' : 'hover:bg-hover'}"
                            onclick={() => openDetail(task)}
                          >
                            <span
                              role="checkbox"
                              tabindex="-1"
                              aria-checked={true}
                              onclick={(e) => {
                                e.stopPropagation();
                                animateUncomplete(task.id);
                              }}
                              onkeydown={(e) => {
                                if (e.key === "Enter" || e.key === " ") {
                                  e.preventDefault();
                                  e.stopPropagation();
                                  animateUncomplete(task.id);
                                }
                              }}
                              class="flex h-4 w-4 shrink-0 items-center justify-center rounded-full border-[1.5px] transition-colors duration-100
                                {checkboxDoneColor()}"
                            >
                              <Check class="size-[9px]" strokeWidth={1.75} />
                            </span>

                            <span class="flex min-w-0 flex-1 flex-col gap-0.5">
                              <span class="truncate text-base text-fg-subtle line-through">
                                {task.title}
                              </span>
                              {#if task.tags && task.tags.length > 0}
                                <span class="flex items-center gap-1.5 mt-0.5">
                                  {#each task.tags as tag}
                                    <Tag {tag} />
                                  {/each}
                                </span>
                              {/if}
                            </span>

                            {#if hasChildren}
                              <span
                                role="button"
                                tabindex="-1"
                                onclick={(e) => { e.stopPropagation(); toggleExpand(task.id); }}
                                onkeydown={(e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); e.stopPropagation(); toggleExpand(task.id); } }}
                                class="flex h-5 shrink-0 items-center justify-center rounded text-fg-subtle hover:text-fg-muted"
                              >
                                <span class="flex items-center gap-1">
                                  <span class="text-xs text-fg-subtle tabular-nums">
                                    {subtasks.filter((s) => s.status === "done").length}/{subtasks.length}
                                  </span>
                                  <ChevronDown class="size-3 transition-transform {isExpanded ? '' : '-rotate-90'}" strokeWidth={1.75} />
                                </span>
                              </span>
                            {/if}
                          </button>
                        </TaskContextMenu>
                      </div>

                      {#if hasChildren && isExpanded}
                        {#each subtasks as sub (sub.id)}
                          <div role="listitem">
                            <TaskContextMenu task={sub}>
                              <button
                                class="relative flex w-full items-center gap-3 bg-bg pl-10 pr-4 py-2 text-left transition-colors duration-75 md:pl-12 md:pr-5
                                  {panelOpen && tasks.selectedId === sub.id ? 'bg-accent/5' : 'hover:bg-hover'}"
                                onclick={() => openDetail(sub)}
                              >
                                <CornerDownRight class="size-[11px] shrink-0 text-fg-subtle/40" strokeWidth={1.75} />
                                <span
                                  role="checkbox"
                                  tabindex="-1"
                                  aria-checked={sub.status === "done"}
                                  onclick={(e) => {
                                    e.stopPropagation();
                                    sub.status === "done"
                                      ? animateUncomplete(sub.id)
                                      : animateComplete(sub.id);
                                  }}
                                  onkeydown={(e) => {
                                    if (e.key === "Enter" || e.key === " ") {
                                      e.preventDefault();
                                      e.stopPropagation();
                                      sub.status === "done"
                                        ? animateUncomplete(sub.id)
                                        : animateComplete(sub.id);
                                    }
                                  }}
                                  class="flex h-4 w-4 shrink-0 items-center justify-center rounded-full border-[1.5px] transition-colors duration-100
                                    {sub.status === 'done' ? checkboxDoneColor() : checkboxBorderColor(sub)}"
                                >
                                  <Check class="size-[9px]" strokeWidth={1.75} />
                                </span>
                                <span class="truncate text-sm {sub.status === 'done' ? 'text-fg-subtle line-through' : 'text-fg'}">
                                  {sub.title}
                                </span>
                              </button>
                            </TaskContextMenu>
                          </div>
                        {/each}
                      {/if}
                    {/each}
                  </div>
                {/if}
              </div>
            {/if}
          {/if}
        </div>
      {/if}
    </Page>
  </div>

  <!-- Desktop detail panel -->
  {#if panelOpen}
        <div class="hidden w-90 shrink-0 flex-col border-l border-border bg-bg md:flex">
          {#if panelMode === "add"}
            <form onsubmit={handleAddSubmit} class="flex flex-1 flex-col overflow-hidden">
              <div class="box-content flex h-13 shrink-0 items-center justify-between border-b border-border px-4">
                <h2 class="text-base font-semibold text-fg">New Task</h2>
                <button
                  type="button"
                  onclick={closePanel}
                  class="flex h-7 w-7 items-center justify-center rounded-lg text-fg-subtle hover:bg-hover hover:text-fg-muted"
                >
                  <X class="size-[14px]" strokeWidth={1.75} />
                </button>
              </div>
              {@render detailPanel(false)}
              <div class="border-t border-border px-4 py-3">
                <button
                  type="submit"
                  disabled={!panelTitle.trim()}
                  class="w-full rounded-lg bg-accent py-2 text-base font-medium text-white transition-opacity hover:opacity-90 disabled:opacity-40"
                >
                  Add Task
                </button>
              </div>
            </form>
          {:else}
            <div class="flex flex-1 flex-col overflow-hidden">
              <div class="box-content flex h-13 shrink-0 items-center justify-between border-b border-border px-4">
                <h2 class="text-base font-semibold text-fg">Edit Task</h2>
                <div class="flex items-center gap-1">
                  <Menu>
                    {#snippet trigger({ props })}
                      <IconButton {...props} icon={Ellipsis} label="More actions" />
                    {/snippet}
                    <MenuItem icon={Trash2} label="Delete" danger onSelect={handleDelete} />
                  </Menu>
                  <button
                    type="button"
                    onclick={closePanel}
                    class="flex h-7 w-7 items-center justify-center rounded-lg text-fg-subtle hover:bg-hover hover:text-fg-muted"
                  >
                    <X class="size-[14px]" strokeWidth={1.75} />
                  </button>
                </div>
              </div>
              {@render detailPanel(false)}
            </div>
          {/if}
        </div>
  {/if}

  <!-- Mobile add button, floating above the tab bar -->
  {#if !panelOpen}
    <button
      onclick={() => openAdd()}
      aria-label="New task"
      class="fixed right-4 z-30 flex size-14 items-center justify-center rounded-full bg-accent text-accent-fg shadow-float transition-transform active:scale-95 md:hidden"
      style="bottom: calc(env(safe-area-inset-bottom, 0px) + 3.125rem + 1rem)"
    >
      <Plus class="size-6" strokeWidth={1.75} />
    </button>
  {/if}
</div>

<!-- Mobile detail panel -->
{#if panelOpen}
  <div class="fixed inset-0 z-40 flex flex-col bg-bg md:hidden">
    {#if panelMode === "add"}
      <form onsubmit={handleAddSubmit} class="flex flex-1 flex-col overflow-hidden">
        <div
          class="flex items-center gap-2 border-b border-border px-3 py-2"
          style="padding-top: max(env(safe-area-inset-top, 0px), 10px)"
        >
          <button
            type="button"
            onclick={closePanel}
            class="flex h-9 w-9 items-center justify-center rounded-lg text-fg-muted hover:bg-hover"
          >
            <ArrowLeft class="size-[18px]" strokeWidth={1.75} />
          </button>
          <span class="flex-1"></span>
          <button
            type="submit"
            disabled={!panelTitle.trim()}
            class="flex h-9 items-center rounded-lg bg-accent px-4 text-base font-medium text-white transition-opacity hover:opacity-90 disabled:opacity-40"
          >
            Add
          </button>
        </div>
        {@render detailPanel(true)}
      </form>
    {:else}
      <div class="flex flex-1 flex-col overflow-hidden">
        <div
          class="flex items-center gap-2 border-b border-border px-3 py-2"
          style="padding-top: max(env(safe-area-inset-top, 0px), 10px)"
        >
          <button
            type="button"
            onclick={closePanel}
            class="flex h-9 w-9 items-center justify-center rounded-lg text-fg-muted hover:bg-hover"
          >
            <ArrowLeft class="size-[18px]" strokeWidth={1.75} />
          </button>
          <span class="flex-1"></span>
          <Menu>
                    {#snippet trigger({ props })}
                      <IconButton {...props} icon={Ellipsis} label="More actions" />
                    {/snippet}
                    <MenuItem icon={Trash2} label="Delete" danger onSelect={handleDelete} />
                  </Menu>
        </div>
        {@render detailPanel(true)}
      </div>
    {/if}
  </div>
{/if}

