import { goto } from "$app/navigation";
import type { GoalPatch } from "#lib/api/types.ts";
import { chat } from "#lib/stores/chat.svelte.ts";

/** Hands a message to the agent and opens the conversation. */
export async function askAgent(message: string) {
  chat.draft = message;
  void chat.send();
  await goto("/agent");
}

/** Asks the agent to help make a goal clear, measurable and doable. */
export function sharpen(goal: GoalPatch & { id?: string }) {
  const lines = [
    goal.id
      ? `Help me sharpen my goal "${goal.title}" (id ${goal.id}).`
      : `Help me sharpen a goal I'm setting: "${goal.title}".`,
    goal.why && `Why it matters: ${goal.why}`,
    goal.doneWhen && `Done when: ${goal.doneWhen}`,
    goal.measure === "number" &&
      goal.target &&
      `Target: ${goal.target}${goal.unit ? ` ${goal.unit}` : ""}`,
    goal.obstacle && `What could get in the way: ${goal.obstacle}`,
    "Ask me what you need, then suggest what done looks like, a measure, and the first steps. Update the goal once I agree.",
  ];
  return askAgent(lines.filter(Boolean).join("\n"));
}
