import { ApiError, reportError } from "#lib/api/client.ts";
import { listNotes, noteApi, noteToTask } from "#lib/api/notes.ts";
import { withoutNulls } from "#lib/api/resource.ts";
import type { Note, NotePatch, Task } from "#lib/api/types.ts";
import { Creates, newId } from "./creates.ts";
import { projects } from "./projects.svelte.ts";
import { tasks } from "./tasks.svelte.ts";
import { undoable } from "./undo.ts";

const newestFirst = (a: Note, b: Note) => b.createdAt - a.createdAt;

/** Notes, cached for the app and kept live by the shell. Changes show at
 * once and roll back if the server refuses them. */
class Notes {
  all = $state<Note[]>([]);
  loaded = $state(false);
  /** Deleted or turned into a task locally, waiting for the server. */
  private hidden = $state(new Set<string>());
  private loading: Promise<void> | null = null;
  private creates = new Creates();

  /** Visible notes, newest first. */
  list = $derived(
    this.all.filter((n) => !this.hidden.has(n.id)).sort(newestFirst),
  );

  /** Notes per project id; "" holds those without a project. */
  byProject = $derived.by(() => {
    const map = new Map<string, Note[]>();
    for (const n of this.list) {
      const key = n.projectId ?? "";
      map.set(key, [...(map.get(key) ?? []), n]);
    }
    return map;
  });

  load(): Promise<void> {
    this.loading ??= this.refresh();
    return this.loading;
  }

  async refresh() {
    try {
      this.all = await listNotes();
      this.loaded = true;
    } catch (err) {
      this.loading = null;
      reportError(err, "Couldn't load notes", () => this.load());
    }
  }

  private upsert(note: Note) {
    this.all = this.all.some((n) => n.id === note.id)
      ? this.all.map((n) => (n.id === note.id ? note : n))
      : [...this.all, note];
  }

  private drop(id: string) {
    this.all = this.all.filter((n) => n.id !== id);
  }

  /** Saves a note; it shows at once under its final id. */
  add(patch: NotePatch & { text: string }): Note {
    const now = Date.now();
    const draft: Note = {
      ...withoutNulls<Note>(patch),
      text: patch.text.trim(),
      id: newId(),
      createdAt: now,
      updatedAt: now,
    };
    this.upsert(draft);
    void this.creates.track(draft.id, async () => {
      if (patch.projectId && !(await projects.creates.ready(patch.projectId))) {
        this.drop(draft.id);
        return false;
      }
      try {
        this.upsert(await noteApi.create({ ...patch, id: draft.id }));
        return true;
      } catch (err) {
        this.drop(draft.id);
        reportError(err, "Couldn't save the note", () => this.add(patch));
        return false;
      }
    });
    return draft;
  }

  async update(id: string, patch: NotePatch): Promise<void> {
    const before = this.all.find((n) => n.id === id);
    if (!before) return;
    this.upsert({ ...before, ...withoutNulls<Note>(patch) });
    if (
      !(await this.creates.ready(id)) ||
      (patch.projectId && !(await projects.creates.ready(patch.projectId)))
    )
      return;
    try {
      this.upsert(await noteApi.update(id, patch));
    } catch (err) {
      this.upsert(before);
      reportError(err, "Couldn't save the note", () => this.update(id, patch));
    }
  }

  /** Hides the note at once; it is deleted unless the toast's Undo is used. */
  remove(id: string) {
    this.setHidden(id, true);
    undoable(
      "Note deleted",
      async () => {
        if (!(await this.creates.ready(id))) return;
        try {
          await noteApi.remove(id);
        } catch (err) {
          if (!(err instanceof ApiError && err.status === 404)) {
            reportError(err, "Couldn't delete the note");
            throw err;
          }
        }
        this.drop(id);
        this.setHidden(id, false);
      },
      () => this.setHidden(id, false),
    );
  }

  /** Turns a note into a task in its project; the note leaves at once. */
  async toTask(id: string): Promise<Task | null> {
    this.setHidden(id, true);
    if (!(await this.creates.ready(id))) return null;
    try {
      const task = await noteToTask(id);
      tasks.applyEvent("created", task);
      this.drop(id);
      return task;
    } catch (err) {
      reportError(err, "Couldn't make a task of the note");
      return null;
    } finally {
      this.setHidden(id, false);
    }
  }

  private setHidden(id: string, on: boolean) {
    const next = new Set(this.hidden);
    if (on) next.add(id);
    else next.delete(id);
    this.hidden = next;
  }

  applyEvent(action: "created" | "updated" | "deleted", note: Note) {
    if (action === "deleted") this.drop(note.id);
    else this.upsert(note);
  }
}

export const notes = new Notes();
