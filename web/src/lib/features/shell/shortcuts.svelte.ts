import { mode, setMode } from "mode-watcher";
import { goto } from "$app/navigation";
import { listShortcuts } from "#lib/features/tasks/keys.ts";
import { taskUi } from "#lib/features/tasks/taskUi.svelte.ts";
import { chat } from "#lib/stores/chat.svelte.ts";
import { matchesChord } from "#lib/ui/keys.ts";
import { focusMode } from "./focusMode.svelte.ts";
import { allNav } from "./nav.ts";
import { palette } from "./palette.svelte.ts";
import { sidebar } from "./sidebar.svelte.ts";

interface NewItem {
  label: string;
  run: () => void;
}

class Shortcuts {
  helpOpen = $state(false);
  /** What "n" creates on the current page; a task in the Inbox otherwise. */
  newItem = $state<NewItem | null>(null);
}

export const shortcuts = new Shortcuts();

/** Lets a page take over "n" (a link, an image). Returns a cleanup function. */
export function provideNewItem(label: string, run: () => void): () => void {
  const item = { label, run };
  shortcuts.newItem = item;
  return () => {
    if (shortcuts.newItem === item) shortcuts.newItem = null;
  };
}

/** Shortcuts shown in the "?" sheet, grouped. */
export function shortcutGroups(): {
  title: string;
  items: [string, string][];
}[] {
  return [
    {
      title: "General",
      items: [
        ["mod+k", "Search and commands"],
        ["c", "Message the agent"],
        ["n", shortcuts.newItem?.label ?? "New task"],
        ["shift+mod+l", "Toggle dark mode"],
        ["mod+\\", "Collapse or expand the sidebar"],
        ["?", "Keyboard shortcuts"],
      ],
    },
    {
      title: "Go to",
      items: allNav.map((n) => [`g ${n.key}`, n.label] as [string, string]),
    },
    {
      title: "Today",
      items: [
        ["f", "Focus mode"],
        ["esc", "Leave focus mode"],
      ],
    },
    {
      title: "Tasks",
      items: [["/", "Search tasks"], ...listShortcuts],
    },
    {
      title: "Calendar",
      items: [
        ["d", "Day view"],
        ["w", "Week view"],
        ["m", "Month view"],
        ["t", "Go to today"],
        ["left", "Previous period"],
        ["right", "Next period"],
        ["backspace", "Delete the selected block"],
      ],
    },
  ];
}

function typing(e: KeyboardEvent): boolean {
  const el = e.target as HTMLElement | null;
  return (
    !!el &&
    (el.isContentEditable ||
      ["INPUT", "TEXTAREA", "SELECT"].includes(el.tagName))
  );
}

/** Global key map. Returns a cleanup function. */
export function installShortcuts(): () => void {
  let pendingG = 0;

  function onKeydown(e: KeyboardEvent) {
    if (matchesChord(e, "mod+k")) {
      e.preventDefault();
      palette.open = !palette.open;
      return;
    }
    if (matchesChord(e, "mod+\\")) {
      e.preventDefault();
      sidebar.toggle();
      return;
    }
    if (matchesChord(e, "shift+mod+l")) {
      e.preventDefault();
      setMode(mode.current === "dark" ? "light" : "dark");
      return;
    }
    if (typing(e) || e.metaKey || e.ctrlKey || e.altKey || palette.open) return;
    if (
      e.key === "Escape" &&
      focusMode.on &&
      !(e.target as HTMLElement).closest("[role=dialog],[role=menu]")
    ) {
      focusMode.on = false;
      return;
    }

    if (pendingG && Date.now() - pendingG < 1200) {
      pendingG = 0;
      const target = allNav.find((n) => n.key === e.key.toLowerCase());
      if (target) {
        e.preventDefault();
        void goto(target.href);
      }
      return;
    }
    switch (e.key) {
      case "g":
        e.preventDefault();
        pendingG = Date.now();
        return;
      case "c":
        e.preventDefault();
        chat.focusRequest++;
        void goto("/agent");
        return;
      case "n":
        e.preventDefault();
        if (shortcuts.newItem) shortcuts.newItem.run();
        else taskUi.newTask();
        return;
      case "f":
        if (!focusMode.offered) return;
        e.preventDefault();
        focusMode.toggle();
        return;
      case "?":
        e.preventDefault();
        shortcuts.helpOpen = true;
        return;
    }
  }

  // Capture phase: global keys win over the list keys of the current page.
  window.addEventListener("keydown", onKeydown, true);
  return () => window.removeEventListener("keydown", onKeydown, true);
}
