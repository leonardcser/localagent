<script lang="ts">
import Bell from "@lucide/svelte/icons/bell";
import CircleCheck from "@lucide/svelte/icons/circle-check";
import Circle from "@lucide/svelte/icons/circle";
import Hash from "@lucide/svelte/icons/hash";
import Headphones from "@lucide/svelte/icons/headphones";
import MessageSquarePlus from "@lucide/svelte/icons/message-square-plus";
import Plus from "@lucide/svelte/icons/plus";
import Search from "@lucide/svelte/icons/search";
import SendHorizontal from "@lucide/svelte/icons/send-horizontal";
import SunMoon from "@lucide/svelte/icons/sun-moon";
import { Command, Dialog } from "bits-ui";
import { mode, setMode } from "mode-watcher";
import { goto } from "$app/navigation";
import { areaHref } from "#lib/domain/tags.ts";
import { voice } from "#lib/features/voice/voice.svelte.ts";
import { chat } from "#lib/stores/chat.svelte.ts";
import { push } from "#lib/stores/push.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import Kbd from "#lib/ui/Kbd.svelte";
import type { IconComponent } from "#lib/ui/types.ts";
import { allNav } from "./nav.ts";
import { palette } from "./palette.svelte.ts";

let query = $state("");

$effect(() => {
  if (!palette.open) query = "";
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
    void goto("/");
  });
}

let matches = $derived.by(() => {
  const q = query.trim().toLowerCase();
  if (q.length < 2) return [];
  return tasks.all
    .filter((t) => t.title.toLowerCase().includes(q))
    .sort((a, b) => Number(a.status === "done") - Number(b.status === "done"))
    .slice(0, 6);
});

const itemClass =
  "flex h-ctl-lg cursor-default select-none items-center gap-3 rounded-md px-3 text-base text-fg outline-none data-[selected]:bg-selected touch:h-12";
const headingClass = "px-3 pt-3 pb-1 text-sm font-medium text-fg-subtle";
</script>

{#snippet item(icon: IconComponent, label: string, onSelect: () => void, opts: { keywords?: string[]; shortcut?: string; value?: string } = {})}
  {@const Icon = icon}
  <Command.Item class={itemClass} value={opts.value ?? label} keywords={opts.keywords} {onSelect}>
    <Icon class="size-icon shrink-0 text-fg-muted" strokeWidth={1.75} />
    <span class="min-w-0 flex-1 truncate">{label}</span>
    {#if opts.shortcut}<Kbd keys={opts.shortcut} />{/if}
  </Command.Item>
{/snippet}

<Dialog.Root bind:open={palette.open}>
  <Dialog.Portal>
    <Dialog.Overlay class="fixed inset-0 z-50 bg-scrim animate-[fade-in_120ms_var(--ease-out)]" />
    <Dialog.Content
      class="fixed inset-x-3 top-[max(12px,env(safe-area-inset-top))] z-50 mx-auto max-w-xl overflow-hidden rounded-xl bg-raised shadow-float outline-none animate-[pop-in_140ms_var(--ease-out)] md:top-[16vh]"
    >
      <Dialog.Title class="sr-only">Command palette</Dialog.Title>
      <Command.Root loop>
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
            {#if matches.length > 0}
              <Command.Group>
                <Command.GroupHeading class={headingClass}>Tasks</Command.GroupHeading>
                <Command.GroupItems>
                  {#each matches as t (t.id)}
                    {@render item(
                      t.status === "done" ? CircleCheck : Circle,
                      t.title,
                      () => run(() => goto(`/anytime?select=${encodeURIComponent(t.id)}`)),
                      { value: `task-${t.id}`, keywords: [t.title] },
                    )}
                  {/each}
                </Command.GroupItems>
              </Command.Group>
            {/if}
            <Command.Group>
              <Command.GroupHeading class={headingClass}>Actions</Command.GroupHeading>
              <Command.GroupItems>
                {@render item(Plus, "New task", () => run(() => goto("/inbox?new")), { shortcut: "n" })}
                {@render item(MessageSquarePlus, "Message the agent", () =>
                  run(() => {
                    chat.focusRequest++;
                    void goto("/");
                  }), { shortcut: "c" })}
                {@render item(Headphones, "Start voice mode", () => run(() => voice.start()), { keywords: ["talk", "speak"] })}
                {@render item(SunMoon, mode.current === "dark" ? "Switch to light mode" : "Switch to dark mode", () =>
                  run(() => setMode(mode.current === "dark" ? "light" : "dark")), { keywords: ["theme", "appearance"], shortcut: "shift+mod+l" })}
                {#if push.supported && push.permission !== "granted"}
                  {@render item(Bell, "Enable notifications", () => run(() => push.enable()))}
                {/if}
              </Command.GroupItems>
            </Command.Group>
            <Command.Group>
              <Command.GroupHeading class={headingClass}>Go to</Command.GroupHeading>
              <Command.GroupItems>
                {#each allNav as nav (nav.id)}
                  {@render item(nav.icon, nav.label, () => run(() => goto(nav.href)), { shortcut: `g ${nav.key}` })}
                {/each}
                {#each tasks.allTags as tag (tag)}
                  {@render item(Hash, tag.replaceAll("::", " / "), () => run(() => goto(areaHref(tag))), { value: `area-${tag}`, keywords: [tag] })}
                {/each}
              </Command.GroupItems>
            </Command.Group>
            {#if query.trim()}
              <Command.Item forceMount class={itemClass} value="ask-agent" onSelect={ask}>
                <SendHorizontal class="size-icon shrink-0 text-accent" strokeWidth={1.75} />
                <span class="min-w-0 flex-1 truncate">
                  <span class="text-fg-muted">Ask the agent:</span> {query.trim()}
                </span>
                <Kbd keys="enter" />
              </Command.Item>
            {/if}
          </Command.Viewport>
        </Command.List>
      </Command.Root>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>
