import { ApiError, reportError } from "#lib/api/client.ts";
import {
  listProjects,
  type Picture,
  projectApi,
  setPicture,
} from "#lib/api/projects.ts";
import { withoutNulls } from "#lib/api/resource.ts";
import type { Project, ProjectPatch } from "#lib/api/types.ts";
import { byTitle } from "#lib/domain/projects.ts";
import { Creates, newId } from "./creates.ts";
import { tags } from "./tags.svelte.ts";
import { undoable } from "./undo.ts";

/** Projects, cached for the app and kept live by the shell. Changes show at
 * once and roll back if the server refuses them. */
class Projects {
  all = $state<Project[]>([]);
  loaded = $state(false);
  /** Deleted locally, waiting for the Undo toast to expire. */
  private hidden = $state(new Set<string>());
  private loading: Promise<void> | null = null;
  readonly creates = new Creates();

  /** Visible projects by title. */
  list = $derived(this.all.filter((p) => !this.hidden.has(p.id)).sort(byTitle));
  byId = $derived(new Map(this.list.map((p) => [p.id, p])));
  active = $derived(this.list.filter((p) => p.status === "active"));

  load(): Promise<void> {
    this.loading ??= this.refresh();
    return this.loading;
  }

  async refresh() {
    try {
      this.all = await listProjects();
      this.loaded = true;
    } catch (err) {
      this.loading = null;
      reportError(err, "Couldn't load projects", () => this.load());
    }
  }

  private upsert(project: Project) {
    this.all = this.all.some((p) => p.id === project.id)
      ? this.all.map((p) => (p.id === project.id ? project : p))
      : [...this.all, project];
  }

  private drop(id: string) {
    this.all = this.all.filter((p) => p.id !== id);
  }

  /** Adds a project; it shows at once under its final id. */
  add(patch: ProjectPatch & { title: string }): Project {
    const now = Date.now();
    const project: Project = {
      icon: "work",
      ...withoutNulls<Project>(patch),
      title: patch.title,
      id: newId(),
      status: patch.status ?? "active",
      createdAt: now,
      updatedAt: now,
    };
    this.upsert(project);
    void this.creates.track(project.id, async () => {
      if (patch.tagId && !(await tags.creates.allReady([patch.tagId]))) {
        this.drop(project.id);
        return false;
      }
      try {
        this.upsert(await projectApi.create({ ...patch, id: project.id }));
        return true;
      } catch (err) {
        this.drop(project.id);
        reportError(err, "Couldn't add the project", () => this.add(patch));
        return false;
      }
    });
    return project;
  }

  async update(id: string, patch: ProjectPatch): Promise<Project | null> {
    const before = this.all.find((p) => p.id === id);
    if (!before) return null;
    const status = patch.status ?? before.status;
    this.upsert({
      ...before,
      ...withoutNulls<Project>(patch),
      closedAt: status === "done" ? (before.closedAt ?? Date.now()) : undefined,
    });
    if (!(await this.creates.ready(id))) return null;
    try {
      const updated = await projectApi.update(id, patch);
      this.upsert(updated);
      return updated;
    } catch (err) {
      this.upsert(before);
      reportError(err, "Couldn't save the project", () =>
        this.update(id, patch),
      );
      return null;
    }
  }

  /** Shows a picture or a site's icon instead of the icon; null shows the
   * icon again. */
  async setPicture(id: string, picture: Picture): Promise<void> {
    if (!(await this.creates.ready(id))) return;
    try {
      this.upsert(await setPicture(id, picture));
    } catch (err) {
      reportError(
        err,
        picture ? "Couldn't set the picture" : "Couldn't remove the picture",
        () => this.setPicture(id, picture),
      );
    }
  }

  /** Hides the project at once; it is deleted unless the toast's Undo is used. */
  remove(id: string) {
    this.setHidden(id, true);
    undoable(
      "Project deleted",
      async () => {
        if (!(await this.creates.ready(id))) return;
        try {
          await projectApi.remove(id);
        } catch (err) {
          if (!(err instanceof ApiError && err.status === 404)) {
            reportError(err, "Couldn't delete the project");
            throw err;
          }
        }
        this.drop(id);
        this.setHidden(id, false);
      },
      () => this.setHidden(id, false),
    );
  }

  private setHidden(id: string, on: boolean) {
    const next = new Set(this.hidden);
    if (on) next.add(id);
    else next.delete(id);
    this.hidden = next;
  }

  applyEvent(action: "created" | "updated" | "deleted", project: Project) {
    if (action === "deleted") this.drop(project.id);
    else this.upsert(project);
  }
}

export const projects = new Projects();
