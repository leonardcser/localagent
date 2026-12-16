import type { Project } from "#lib/api/types.ts";

/** The project being edited, or a new one. */
class ProjectUi {
  draft = $state<{ project?: Project } | null>(null);

  edit(project: Project) {
    this.draft = { project };
  }

  add() {
    this.draft = {};
  }

  close() {
    this.draft = null;
  }
}

export const projectUi = new ProjectUi();
