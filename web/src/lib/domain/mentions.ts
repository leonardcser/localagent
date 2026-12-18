import type { Note, Project, Task } from "#lib/api/types.ts";
import { isOpen } from "./taskQuery.ts";

// A mention is a Markdown link to a task, note or project, [label](task:id),
// written in note text, task notes and project descriptions. The label is
// the title when it was written; the app shows the current one.

export type MentionKind = "task" | "note" | "project";

/** An item that can be mentioned. */
export interface Ref {
  kind: MentionKind;
  id: string;
}

/** A run of text, or a mention with the label it was written with. */
export type Segment = { text: string } | { ref: Ref; label: string };

const MENTION = /\[([^[\]\n]*)\]\((task|note|project):([0-9a-f]{16})\)/g;

export const refKey = (ref: Ref) => `${ref.kind}:${ref.id}`;

/** The ref a link target such as `task:<id>` stands for. */
export function parseRef(href: string): Ref | undefined {
  const m = /^(task|note|project):([0-9a-f]{16})$/.exec(href);
  return m ? { kind: m[1] as MentionKind, id: m[2] } : undefined;
}

/** Text split into plain runs and mentions, in order. */
export function segments(text: string): Segment[] {
  const out: Segment[] = [];
  let last = 0;
  for (const m of text.matchAll(MENTION)) {
    if (m.index > last) out.push({ text: text.slice(last, m.index) });
    out.push({ label: m[1], ref: { kind: m[2] as MentionKind, id: m[3] } });
    last = m.index + m[0].length;
  }
  if (last < text.length) out.push({ text: text.slice(last) });
  return out;
}

/** Text with each mention as its label. */
export const plainText = (text: string) =>
  segments(text)
    .map((s) => ("ref" in s ? s.label : s.text))
    .join("");

/** A note as a mention names it: its first line. */
export const noteTitle = (note: Note) =>
  plainText(note.text.split("\n", 1)[0]).trim();

/** The items a text mentions, each once. */
export function mentioned(text: string): Ref[] {
  const seen = new Map<string, Ref>();
  for (const s of segments(text))
    if ("ref" in s) seen.set(refKey(s.ref), s.ref);
  return [...seen.values()];
}

/** The text of a mention of `ref` labeled `title`. */
export function mentionText(ref: Ref, title: string): string {
  const label = title
    .replace(/\s+/g, " ")
    .replace(/\[/g, "(")
    .replace(/\]/g, ")")
    .trim();
  return `[${label}](${refKey(ref)})`;
}

/**
 * The mention being typed before `caret`: an `@` at the start of a word, and
 * the query typed right after it on the same line.
 */
export function typedMention(
  text: string,
  caret: number,
): { start: number; query: string } | null {
  const m = /(?:^|\s)@((?!\s)[^\n@[\]]{0,40})$/.exec(text.slice(0, caret));
  if (!m) return null;
  return { start: caret - m[1].length - 1, query: m[1] };
}

/** An item the mention picker offers. */
export interface Candidate {
  ref: Ref;
  title: string;
}

const MAX_CANDIDATES = 8;

/**
 * Items whose title holds `query`, best match first: titles that start with
 * it, then projects, open tasks, notes and closed tasks, recent first.
 * Without a query, the recent ones. `self` is left out.
 */
export function mentionCandidates(
  query: string,
  items: { tasks: Task[]; notes: Note[]; projects: Project[] },
  self?: Ref,
): Candidate[] {
  const q = query.trim().toLowerCase();
  const pool = [
    ...items.projects.map((p) => ({
      ref: { kind: "project" as const, id: p.id },
      title: p.title,
      tier: p.status === "done" ? 3 : 0,
      updated: p.updatedAt,
    })),
    ...items.tasks.map((t) => ({
      ref: { kind: "task" as const, id: t.id },
      title: t.title,
      tier: isOpen(t) ? 1 : 3,
      updated: t.updatedAt,
    })),
    ...items.notes.map((n) => ({
      ref: { kind: "note" as const, id: n.id },
      title: noteTitle(n),
      tier: 2,
      updated: n.updatedAt,
    })),
  ];
  const skip = self && refKey(self);
  return pool
    .filter((c) => refKey(c.ref) !== skip)
    .map((c) => ({ ...c, at: c.title.toLowerCase().indexOf(q) }))
    .filter((c) => c.at >= 0)
    .sort(
      (a, b) =>
        Number(a.at > 0) - Number(b.at > 0) ||
        a.tier - b.tier ||
        b.updated - a.updated,
    )
    .slice(0, MAX_CANDIDATES)
    .map(({ ref, title }) => ({ ref, title }));
}

/** For each mentioned item (by `refKey`), the items that mention it. */
export function mentionIndex(items: {
  tasks: Task[];
  notes: Note[];
  projects: Project[];
}): Map<string, Ref[]> {
  const index = new Map<string, Ref[]>();
  const add = (source: Ref, text: string | undefined) => {
    if (!text?.includes("](")) return;
    for (const target of mentioned(text)) {
      const key = refKey(target);
      if (key === refKey(source)) continue;
      index.set(key, [...(index.get(key) ?? []), source]);
    }
  };
  for (const p of items.projects)
    add({ kind: "project", id: p.id }, p.description);
  for (const t of items.tasks) add({ kind: "task", id: t.id }, t.notes);
  for (const n of items.notes) add({ kind: "note", id: n.id }, n.text);
  return index;
}
