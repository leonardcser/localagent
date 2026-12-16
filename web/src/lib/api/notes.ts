import { request } from "./client.ts";
import { resource } from "./resource.ts";
import type { Note, NotePatch, Task } from "./types.ts";

export const noteApi = resource<Note, NotePatch>("/api/notes");

export async function listNotes(): Promise<Note[]> {
  return (await request<{ notes: Note[] }>("GET", "/api/notes")).notes;
}

/** Turns a note into a task in its project; the note is gone after. */
export function noteToTask(id: string) {
  return request<Task>("POST", `/api/notes/${encodeURIComponent(id)}/task`);
}
