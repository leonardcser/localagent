import { mode, setMode } from "mode-watcher";
import { goto } from "$app/navigation";
import { chat } from "#lib/stores/chat.svelte.ts";
import { matchesChord } from "#lib/ui/keys.ts";
import { allNav } from "./nav.ts";
import { palette } from "./palette.svelte.ts";

/** Shortcuts shown in the "?" sheet, grouped. */
export const shortcutGroups: { title: string; items: [string, string][] }[] = [
  {
    title: "General",
    items: [
      ["mod+k", "Search and commands"],
      ["c", "Message the agent"],
      ["n", "New task"],
      ["shift+mod+l", "Toggle dark mode"],
      ["?", "Keyboard shortcuts"],
    ],
  },
  {
    title: "Go to",
    items: allNav.map((n) => [`g ${n.key}`, n.label] as [string, string]),
  },
  {
    title: "Tasks",
    items: [
      ["/", "Search tasks"],
      ["j", "Next task"],
      ["k", "Previous task"],
      ["esc", "Close or clear selection"],
    ],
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

class Shortcuts {
  helpOpen = $state(false);
}

export const shortcuts = new Shortcuts();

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
    if (matchesChord(e, "shift+mod+l")) {
      e.preventDefault();
      setMode(mode.current === "dark" ? "light" : "dark");
      return;
    }
    if (typing(e) || e.metaKey || e.ctrlKey || e.altKey || palette.open) return;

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
        pendingG = Date.now();
        return;
      case "c":
        e.preventDefault();
        chat.focusRequest++;
        void goto("/");
        return;
      case "n":
        e.preventDefault();
        void goto(
          location.pathname === "/" ||
            location.pathname === "/upcoming" ||
            location.pathname === "/settings"
            ? "/inbox?new"
            : `${location.pathname}?new`,
        );
        return;
      case "?":
        e.preventDefault();
        shortcuts.helpOpen = true;
        return;
    }
  }

  window.addEventListener("keydown", onKeydown);
  return () => window.removeEventListener("keydown", onKeydown);
}
