import Circle from "@lucide/svelte/icons/circle";
import CircleCheck from "@lucide/svelte/icons/circle-check";
import { lookIcon } from "#lib/features/icons/icons.ts";
import type { IconComponent } from "#lib/ui/types.ts";
import type { CalendarItem, EntryItem } from "./items.ts";

/**
 * How fixed an item is, which its surface shows: an event is set unless
 * tentative, a block is time the user planned and can move, a task is only
 * due then. Anything done or cancelled fades the same way.
 */
export type Surface = "event" | "tentative" | "block" | "task" | "done";

export interface ItemLook {
  surface: Surface;
  /** What it is, in words. */
  name: string;
  /** What a block is for. */
  icon?: IconComponent;
}

function surface(item: CalendarItem): Surface {
  if (item.done) return "done";
  if (item.kind === "task") return "task";
  if (!item.entry.title) return "block";
  return item.entry.status === "tentative" ? "tentative" : "event";
}

/** What a block is for, in words and as an icon. */
function owner({ habit, project, done }: EntryItem): Omit<ItemLook, "surface"> {
  if (habit) return { name: "Habit", icon: lookIcon(habit.icon) };
  if (project) return { name: "Project", icon: lookIcon(project.icon) };
  return { name: "Time block", icon: done ? CircleCheck : Circle };
}

export function itemLook(item: CalendarItem): ItemLook {
  const look = { surface: surface(item) };
  if (item.kind === "task") return { ...look, name: "Task" };
  if (item.entry.title) return { ...look, name: "Event" };
  return { ...look, ...owner(item) };
}
