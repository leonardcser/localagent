import { ApiError, reportError } from "#lib/api/client.ts";
import { goalApi, listGoals, logGoal, nextPeriod } from "#lib/api/goals.ts";
import { withoutNulls } from "#lib/api/resource.ts";
import type { Goal, GoalPatch } from "#lib/api/types.ts";
import { lastRank } from "#lib/domain/ordering.ts";
import { Creates, newId } from "./creates.ts";
import { tags } from "./tags.svelte.ts";
import { undoable } from "./undo.ts";

/** Goals, cached for the app and kept live by the shell. Changes show at
 * once and roll back if the server refuses them. */
class Goals {
  all = $state<Goal[]>([]);
  loaded = $state(false);
  /** Deleted locally, waiting for the Undo toast to expire. */
  private hidden = $state(new Set<string>());
  private loading: Promise<void> | null = null;
  readonly creates = new Creates();

  /** Visible goals in order. */
  list = $derived(this.all.filter((g) => !this.hidden.has(g.id)));
  byId = $derived(new Map(this.list.map((g) => [g.id, g])));
  active = $derived(this.list.filter((g) => g.status === "active"));

  load(): Promise<void> {
    this.loading ??= this.refresh();
    return this.loading;
  }

  async refresh() {
    try {
      this.all = await listGoals();
      this.loaded = true;
    } catch (err) {
      this.loading = null;
      reportError(err, "Couldn't load goals", () => this.load());
    }
  }

  private upsert(goal: Goal) {
    this.all = this.all.some((g) => g.id === goal.id)
      ? this.all.map((g) => (g.id === goal.id ? goal : g))
      : [...this.all, goal];
  }

  /** Adds a goal; it shows at once under its final id. */
  add(
    patch: GoalPatch & { title: string; startOn: string; endOn: string },
  ): Goal {
    const now = Date.now();
    const goal: Goal = {
      horizon: "week",
      icon: "target",
      measure: "done",
      stretch: false,
      ...withoutNulls<Goal>(patch),
      title: patch.title,
      startOn: patch.startOn,
      endOn: patch.endOn,
      id: newId(),
      status: "active",
      rank: lastRank(this.all.map((g) => g.rank)),
      days: {},
      createdAt: now,
      updatedAt: now,
    };
    this.upsert(goal);
    void this.creates.track(goal.id, async () => {
      if (patch.tagId && !(await tags.creates.allReady([patch.tagId]))) {
        this.drop(goal.id);
        return false;
      }
      try {
        this.upsert(
          await goalApi.create({ ...patch, id: goal.id, rank: goal.rank }),
        );
        return true;
      } catch (err) {
        this.drop(goal.id);
        reportError(err, "Couldn't add the goal", () => this.add(patch));
        return false;
      }
    });
    return goal;
  }

  private drop(id: string) {
    this.all = this.all.filter((g) => g.id !== id);
  }

  async update(id: string, patch: GoalPatch): Promise<Goal | null> {
    const before = this.all.find((g) => g.id === id);
    if (!before) return null;
    this.upsert({ ...before, ...withoutNulls<Goal>(patch) });
    if (!(await this.creates.ready(id))) return null;
    try {
      const updated = await goalApi.update(id, patch);
      this.upsert(updated);
      return updated;
    } catch (err) {
      this.upsert(before);
      reportError(err, "Couldn't save the goal", () => this.update(id, patch));
      return null;
    }
  }

  /** Sets the progress logged on `day` toward a number goal. */
  async log(id: string, day: string, amount: number) {
    const before = this.all.find((g) => g.id === id);
    if (!before) return;
    const days = { ...before.days };
    if (amount) days[day] = amount;
    else delete days[day];
    this.upsert({ ...before, days });
    if (!(await this.creates.ready(id))) return;
    try {
      this.upsert(await logGoal(id, day, amount));
    } catch (err) {
      this.upsert(before);
      reportError(err, "Couldn't log progress", () =>
        this.log(id, day, amount),
      );
    }
  }

  /** Moves a goal on to its next period, progress kept. */
  async next(id: string) {
    try {
      this.upsert(await nextPeriod(id));
    } catch (err) {
      reportError(err, "Couldn't move the goal");
    }
  }

  /** Hides the goal at once; it is deleted unless the toast's Undo is used. */
  remove(id: string) {
    this.setHidden(id, true);
    undoable(
      "Goal deleted",
      async () => {
        if (!(await this.creates.ready(id))) return;
        try {
          await goalApi.remove(id);
        } catch (err) {
          if (!(err instanceof ApiError && err.status === 404)) {
            reportError(err, "Couldn't delete the goal");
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

  applyEvent(action: "created" | "updated" | "deleted", goal: Goal) {
    if (action === "deleted") this.drop(goal.id);
    else this.upsert(goal);
  }
}

export const goals = new Goals();
