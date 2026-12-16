import type { Goal, GoalPatch } from "#lib/api/types.ts";

/** A goal with the period it starts in, for new goals. */
export type GoalDefaults = Pick<GoalPatch, "horizon" | "startOn" | "parentId">;

/** The goal being edited, or a new one with its defaults. */
class GoalUi {
  draft = $state<{ goal?: Goal; defaults?: GoalDefaults } | null>(null);

  edit(goal: Goal) {
    this.draft = { goal };
  }

  add(defaults: GoalDefaults = {}) {
    this.draft = { defaults };
  }

  close() {
    this.draft = null;
  }
}

export const goalUi = new GoalUi();
