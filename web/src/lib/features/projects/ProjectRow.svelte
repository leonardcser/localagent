<script lang="ts">
import type { Project } from "#lib/api/types.ts";
import { roughDuration } from "#lib/domain/dates.ts";
import { projectHref } from "#lib/domain/projects.ts";
import { displayPath } from "#lib/domain/tags.ts";
import { notes } from "#lib/stores/notes.svelte.ts";
import { sessions } from "#lib/stores/sessions.svelte.ts";
import { tags } from "#lib/stores/tags.svelte.ts";
import { tasks } from "#lib/stores/tasks.svelte.ts";
import { cn } from "#lib/ui/cn.ts";
import RowMenu from "#lib/ui/RowMenu.svelte";
import ProjectMark from "./ProjectMark.svelte";
import { projectActions } from "./actions.ts";

let { project }: { project: Project } = $props();
const uid = $props.id();

let open = $derived(tasks.counts.byProject[project.id] ?? 0);
let noted = $derived(notes.byProject.get(project.id)?.length ?? 0);
let spent = $derived(sessions.projectSpent(project.id));
let running = $derived(sessions.isRunning({ projectId: project.id }));
let meta = $derived(
  [
    running && { text: "Working", tone: "font-medium text-focus" },
    (open > 0 || project.status === "active") && {
      text:
        open === 0
          ? "No open tasks"
          : open === 1
            ? "1 open task"
            : `${open} open tasks`,
      tone: "",
    },
    noted > 0 && {
      text: noted === 1 ? "1 note" : `${noted} notes`,
      tone: "",
    },
    project.tagId && { text: displayPath(tags.path(project.tagId)), tone: "" },
    spent >= 60_000 && { text: `${roughDuration(spent)} spent`, tone: "" },
  ].filter((part) => !!part),
);
</script>

{#snippet leading()}<ProjectMark {project} badge />{/snippet}

<div class={cn("group/row rounded-lg pl-2 transition-colors duration-100 hover:bg-hover [@media(min-width:900px)_and_(pointer:fine)]:pr-3", project.status === "done" && "opacity-60")}>
  <RowMenu name={project.title} {leading} actions={projectActions(project)}>
    <a href={projectHref(project.id)} class="flex min-h-15 min-w-0 items-center gap-3 py-2" aria-describedby="meta-{uid}">
      <ProjectMark {project} badge />
      <span class="min-w-0 flex-1">
        <span class="block font-medium [overflow-wrap:anywhere]">{project.title}</span>
        <span id="meta-{uid}" class="mt-0.5 block text-sm text-fg-muted tabular-nums">
          {#each meta as part, i (part.text)}{#if i}{'\u00a0· '}{/if}<span class={cn('whitespace-nowrap', part.tone)}>{part.text}</span>{/each}
        </span>
      </span>
    </a>
  </RowMenu>
</div>
