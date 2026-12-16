const isMac =
  typeof navigator !== "undefined" &&
  /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);

const symbols: Record<string, string> = {
  mod: isMac ? "⌘" : "Ctrl",
  shift: "⇧",
  alt: isMac ? "⌥" : "Alt",
  enter: "↵",
  esc: "Esc",
  backspace: "⌫",
  up: "↑",
  down: "↓",
  left: "←",
  right: "→",
};

/** "mod+k" -> ["⌘", "K"]; "g t" (a sequence) -> ["G", "T"]. */
export function formatShortcut(keys: string): string[] {
  return keys
    .split(/[+ ]/)
    .filter(Boolean)
    .map((k) => symbols[k.toLowerCase()] ?? k.toUpperCase());
}

/** True when `e` matches a chord like "mod+k" or "shift+/". */
export function matchesChord(e: KeyboardEvent, chord: string): boolean {
  const parts = chord.toLowerCase().split("+");
  const key = parts.pop();
  const mod = parts.includes("mod");
  if (mod !== (isMac ? e.metaKey : e.ctrlKey)) return false;
  if (parts.includes("alt") !== e.altKey) return false;
  if (parts.includes("shift") && !e.shiftKey) return false;
  return e.key.toLowerCase() === key;
}
