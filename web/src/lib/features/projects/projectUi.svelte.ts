import type { Project } from "#lib/api/types.ts";

class ProjectUi {
  /** The project being edited, or a new one. */
  draft = $state<{ project?: Project } | null>(null);
  /** The project a link is being added to. */
  linking = $state<Project | null>(null);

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
