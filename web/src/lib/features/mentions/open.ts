import { goto } from "$app/navigation";
import type { Ref } from "#lib/domain/mentions.ts";
import { noteHref } from "#lib/domain/notes.ts";
import { projectHref } from "#lib/domain/projects.ts";
import { taskUi } from "#lib/features/tasks/taskUi.svelte.ts";
import { mentions } from "#lib/stores/mentions.svelte.ts";

/**
 * Shows a mentioned item: a task in place, a project's page, a note in Notes.
 * One that is gone does nothing.
 */
export function openMention(ref: Ref) {
  if (!mentions.resolve(ref)) return;
  if (ref.kind === "task") taskUi.open(ref.id);
  else
    void goto(ref.kind === "project" ? projectHref(ref.id) : noteHref(ref.id));
}
