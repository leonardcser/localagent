<script lang="ts">
import Bell from "@lucide/svelte/icons/bell";
import Circle from "@lucide/svelte/icons/circle";
import CircleCheck from "@lucide/svelte/icons/circle-check";
import CircleDot from "@lucide/svelte/icons/circle-dot";
import Hash from "@lucide/svelte/icons/hash";
import Phone from "@lucide/svelte/icons/phone";
import LinkIcon from "@lucide/svelte/icons/link";
import MessageSquarePlus from "@lucide/svelte/icons/message-square-plus";
import Plus from "@lucide/svelte/icons/plus";
import Search from "@lucide/svelte/icons/search";
import SendHorizontal from "@lucide/svelte/icons/send-horizontal";
import SunMoon from "@lucide/svelte/icons/sun-moon";
import { Command, computeCommandScore, Dialog } from "bits-ui";
import { mode, setMode } from "mode-watcher";
import { goto } from "$app/navigation";
import { hostname, linkTitle, searchLinks } from "#lib/domain/links.ts";
import { projectHref } from "#lib/domain/projects.ts";
import { areaHref, SEPARATOR } from "#lib/domain/tags.ts";
import { searchTasks } from "#lib/domain/taskQuery.ts";
import { taskUi } from "#lib/features/tasks/taskUi.svelte.ts";
import { voice } from "#lib/features/voice/voice.svelte.ts";
import { chat } from "#lib/stores/chat.svelte.ts";
import { lookIcon } from "#lib/features/icons/icons.ts";
import { links } from "#lib/stores/links.svelte.ts";
import { projects } from "#lib/stores/projects.svelte.ts";
import { push } from "#lib/stores/push.svelte.ts";
import { tags } from "#lib/stores/tags.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Kbd from "#lib/ui/Kbd.svelte";
import type { IconComponent } from "#lib/ui/types.ts";
import { allNav } from "./nav.ts";
import { palette } from "./palette.svelte.ts";

let query = $state("");

$effect(() => {
  if (palette.open) void links.load();
  else query = "";
});

function run(action: () => void) {
  palette.hide();
  action();
}

function ask() {
  const text = query.trim();
  run(() => {
    chat.draft = text;
    void chat.send();
    void goto("/agent");
  });
}

interface Entry {
  id: string;
  icon: IconComponent;
  label: string;
  run: () => void;
  keywords?: string[];
  shortcut?: string;
}

// The palette filters and orders every group itself (bits-ui's own sorting
// moves DOM nodes behind Svelte's back and leaves stale rows): tasks and
// links by the domain searches, actions and places by fuzzy score.
let q = $derived(query.trim());
let taskMatches = $derived(
  q ? searchTasks(tasks.all, q, 8, (id) => tags.path(id)) : [],
);
let linkMatches = $derived(q ? searchLinks(links.list, q) : []);

let actions = $derived.by((): Entry[] => {
  const dark = mode.current === "dark";
  const list: Entry[] = [
    {
      id: "new-task",
      icon: Plus,
      label: "New task",
      run: () => taskUi.newTask(),
      shortcut: "n",
    },
    {
      id: "message",
      icon: MessageSquarePlus,
      label: "Message the agent",
      run: () => {
        chat.focusRequest++;
        void goto("/agent");
      },
      shortcut: "c",
    },
    {
      id: "voice",
      icon: Phone,
      label: "Start a voice call",
      run: () => voice.start(),
      keywords: ["talk", "speak", "voice", "call"],
    },
    {
      id: "theme",
      icon: SunMoon,
      label: dark ? "Switch to light mode" : "Switch to dark mode",
      run: () => setMode(dark ? "light" : "dark"),
      keywords: ["theme", "appearance"],
      shortcut: "shift+mod+l",
    },
  ];
  if (push.supported && push.permission !== "granted")
    list.push({
      id: "push",
      icon: Bell,
      label: "Enable notifications",
      run: () => push.enable(),
    });
  return list;
});

let places = $derived<Entry[]>([
  ...allNav.map((nav) => ({
    id: nav.id,
    icon: nav.icon,
    label: nav.label,
    run: () => goto(nav.href),
    shortcut: `g ${nav.key}`,
  })),
  ...projects.list
    .filter((p) => p.status !== "done")
    .map((p) => ({
      id: `project-${p.id}`,
      icon: lookIcon(p.icon),
      label: p.title,
      run: () => goto(projectHref(p.id)),
      keywords: ["project"],
    })),
  ...tags.all.map((tag) => {
    const path = tags.path(tag.id);
    return {
      id: `area-${tag.id}`,
      icon: Hash,
      label: path.replaceAll(SEPARATOR, " / "),
      run: () => goto(areaHref(path)),
      keywords: [path],
    };
  }),
]);

function fuzzy(list: Entry[], search: string): Entry[] {
  if (!search) return list;
  return list
    .map((e) => ({ e, s: computeCommandScore(e.label, search, e.keywords) }))
    .filter((x) => x.s > 0)
    .sort((x, y) => y.s - x.s)
    .map((x) => x.e);
}

let shownActions = $derived(fuzzy(actions, q));
let shownPlaces = $derived(fuzzy(places, q));

const itemClass =
  "flex h-ctl-lg cursor-default select-none items-center gap-3 rounded-md px-3 text-base text-fg outline-none data-[selected]:bg-selected touch:h-12";
const headingClass = "px-3 pt-3 pb-1 text-sm font-medium text-fg-subtle";
</script>

{#snippet item(entry: Entry)}
  {@const Icon = entry.icon}
  <Command.Item class={itemClass} value={entry.id} onSelect={() => run(entry.run)}>
    <Icon class="size-icon shrink-0 text-fg-muted" strokeWidth={1.75} />
    <span class="min-w-0 flex-1 truncate">{entry.label}</span>
    {#if entry.shortcut}<Kbd keys={entry.shortcut} />{/if}
  </Command.Item>
{/snippet}

<Dialog.Root bind:open={palette.open}>
  <Dialog.Portal>
    <Dialog.Overlay class="fixed inset-0 z-50 bg-scrim animate-[fade-in_120ms_var(--ease-out)]" />
    <Dialog.Content
      class="fixed inset-x-3 top-[max(12px,env(safe-area-inset-top))] z-50 mx-auto max-w-xl overflow-hidden rounded-xl bg-raised shadow-float outline-none animate-[pop-in_140ms_var(--ease-out)] md:top-[16vh]"
    >
      <Dialog.Title class="sr-only">Command palette</Dialog.Title>
      <Command.Root loop shouldFilter={false}>
        <div class="flex h-13 items-center gap-3 border-b border-border px-4">
          <Search class="size-icon shrink-0 text-fg-subtle" strokeWidth={1.75} />
          <Command.Input
            bind:value={query}
            placeholder="Search or ask the agent"
            class="h-full min-w-0 flex-1 bg-transparent text-lg text-fg outline-none placeholder:text-fg-subtle touch:text-base"
          />
          <Kbd keys="esc" />
        </div>
        <Command.List class="max-h-[min(420px,60dvh)] overflow-y-auto overscroll-contain p-1.5">
          <Command.Viewport>
            {#if taskMatches.length > 0}
              <Command.Group>
                <Command.GroupHeading class={headingClass}>Tasks</Command.GroupHeading>
                <Command.GroupItems>
                  {#each taskMatches as t (t.id)}
                    {@render item({
                      id: `task-${t.id}`,
                      icon: t.status === "done" ? CircleCheck : t.status === "doing" ? CircleDot : Circle,
                      label: t.title,
                      run: () => taskUi.open(t.id),
                    })}
                  {/each}
                </Command.GroupItems>
              </Command.Group>
            {/if}
            {#if linkMatches.length > 0}
              <Command.Group>
                <Command.GroupHeading class={headingClass}>Links</Command.GroupHeading>
                <Command.GroupItems>
                  {#each linkMatches as l (l.id)}
                    <Command.Item
                      class={itemClass}
                      value={`link-${l.id}`}
                      onSelect={() => run(() => window.open(l.url, "_blank", "noopener,noreferrer"))}
                    >
                      <LinkIcon class="size-icon shrink-0 text-fg-muted" strokeWidth={1.75} />
                      <span class="min-w-0 flex-1 truncate">{linkTitle(l)}</span>
                      <span class="max-w-40 shrink-0 truncate text-sm text-fg-subtle">{hostname(l.url)}</span>
                    </Command.Item>
                  {/each}
                </Command.GroupItems>
              </Command.Group>
            {/if}
            {#if shownActions.length > 0}
              <Command.Group>
                <Command.GroupHeading class={headingClass}>Actions</Command.GroupHeading>
                <Command.GroupItems>
                  {#each shownActions as entry (entry.id)}{@render item(entry)}{/each}
                </Command.GroupItems>
              </Command.Group>
            {/if}
            {#if shownPlaces.length > 0}
              <Command.Group>
                <Command.GroupHeading class={headingClass}>Go to</Command.GroupHeading>
                <Command.GroupItems>
                  {#each shownPlaces as entry (entry.id)}{@render item(entry)}{/each}
                </Command.GroupItems>
              </Command.Group>
            {/if}
            {#if q}
              <Command.Group>
                <Command.GroupItems>
                  <Command.Item class={itemClass} value="ask-agent" onSelect={ask}>
                    <SendHorizontal class="size-icon shrink-0 text-accent" strokeWidth={1.75} />
                    <span class="min-w-0 flex-1 truncate">
                      <span class="text-fg-muted">Ask the agent:</span> {q}
                    </span>
                  </Command.Item>
                </Command.GroupItems>
              </Command.Group>
            {/if}
          </Command.Viewport>
        </Command.List>
      </Command.Root>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>
