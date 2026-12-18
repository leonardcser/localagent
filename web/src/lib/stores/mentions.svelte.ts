import type { Note, Project, Task } from "#lib/api/types.ts";
import { mentionIndex, type Ref, refKey } from "#lib/domain/mentions.ts";
import { notes } from "./notes.svelte.ts";
import { projects } from "./projects.svelte.ts";
import { tasks } from "./tasks.svelte.ts";

/** What a ref points at now. */
export type Mentionable =
  | { kind: "task"; item: Task }
  | { kind: "note"; item: Note }
  | { kind: "project"; item: Project };

/** Mentions between tasks, notes and projects, from the cached records. */
class Mentions {
  /** Whether a ref that resolves to nothing is really gone. */
  loaded = $derived(tasks.loaded && notes.loaded && projects.loaded);
  private index = $derived(
    mentionIndex({
      tasks: tasks.all,
      notes: notes.list,
      projects: projects.list,
    }),
  );
  private notesById = $derived(new Map(notes.list.map((n) => [n.id, n])));

  /** The items that mention `ref`. */
  of(ref: Ref): Ref[] {
    return this.index.get(refKey(ref)) ?? [];
  }

  /** The item `ref` points at, unless it is gone. */
  resolve(ref: Ref): Mentionable | undefined {
    if (ref.kind === "task") {
      const item = tasks.byId.get(ref.id);
      return item && { kind: "task", item };
    }
    if (ref.kind === "note") {
      const item = this.notesById.get(ref.id);
      return item && { kind: "note", item };
    }
    const item = projects.byId.get(ref.id);
    return item && { kind: "project", item };
  }
}

export const mentions = new Mentions();
