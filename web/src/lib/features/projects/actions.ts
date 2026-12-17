import CalendarClock from "@lucide/svelte/icons/calendar-clock";
import Check from "@lucide/svelte/icons/check";
import LinkIcon from "@lucide/svelte/icons/link";
import Pause from "@lucide/svelte/icons/pause";
import Pencil from "@lucide/svelte/icons/pencil";
import Play from "@lucide/svelte/icons/play";
import Square from "@lucide/svelte/icons/square";
import Timer from "@lucide/svelte/icons/timer";
import Trash2 from "@lucide/svelte/icons/trash-2";
import Undo2 from "@lucide/svelte/icons/undo-2";
import type { Project, ProjectStatus } from "#lib/api/types.ts";
import { addBlockFor } from "#lib/features/calendar/calendar.svelte.ts";
import { sessionUi } from "#lib/features/sessions/sessionUi.svelte.ts";
import { projects } from "#lib/stores/projects.svelte.ts";
import { sessions } from "#lib/stores/sessions.svelte.ts";
import type { RowAction } from "#lib/ui/types.ts";
import { projectUi } from "./projectUi.svelte.ts";

/** What can be done with a project, from its row or its page. */
export function projectActions(p: Project): RowAction[] {
  const active = p.status === "active";
  const running = sessions.isRunning({ projectId: p.id });
  const owner = { projectId: p.id };
  const status = (s: ProjectStatus) => () =>
    void projects.update(p.id, { status: s });
  const all: (RowAction & { visible: boolean })[] = [
    {
      label: running ? "Stop session" : "Start session",
      icon: running ? Square : Play,
      visible: active,
      run: () => void sessions.toggle(owner),
    },
    {
      label: "Log time",
      icon: Timer,
      visible: true,
      run: () => sessionUi.log(owner),
    },
    {
      label: "Add time block",
      icon: CalendarClock,
      visible: active,
      run: () => void addBlockFor(owner),
    },
    {
      label: "Add link",
      icon: LinkIcon,
      visible: true,
      run: () => (projectUi.linking = p),
    },
    {
      label: "Edit project",
      icon: Pencil,
      visible: true,
      run: () => projectUi.edit(p),
    },
    {
      label: p.status === "paused" ? "Resume" : "Pause",
      icon: p.status === "paused" ? Play : Pause,
      visible: p.status !== "done",
      run: status(p.status === "paused" ? "active" : "paused"),
    },
    {
      label: p.status === "done" ? "Reopen" : "Mark done",
      icon: p.status === "done" ? Undo2 : Check,
      visible: true,
      run: status(p.status === "done" ? "active" : "done"),
    },
    {
      label: "Delete project",
      icon: Trash2,
      danger: true,
      visible: true,
      run: () => projects.remove(p.id),
    },
  ];
  return all.filter((a) => a.visible);
}
