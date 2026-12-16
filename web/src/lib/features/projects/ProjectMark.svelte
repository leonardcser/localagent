<script lang="ts">
import { projectImage } from "#lib/api/projects.ts";
import type { Project } from "#lib/api/types.ts";
import IconBadge from "#lib/features/icons/IconBadge.svelte";
import { lookColor, lookIcon } from "#lib/features/icons/icons.ts";
import { cn } from "#lib/ui/cn.ts";

// A project's picture, else its icon in its color. As a badge, it sits in a
// circle like a habit's or goal's.
let {
  project,
  badge = false,
  class: className = "size-icon",
}: { project: Project; badge?: boolean; class?: string } = $props();

let Icon = $derived(lookIcon(project.icon));
</script>

{#if badge && project.image}
  <span aria-hidden="true" class="grid size-10 shrink-0 place-items-center rounded-full bg-fill">
    <img src={projectImage(project)} alt="" class="size-6 rounded-[22%] object-cover" />
  </span>
{:else if badge}
  <IconBadge look={project} />
{:else if project.image}
  <img src={projectImage(project)} alt="" aria-hidden="true" class={cn("shrink-0 rounded-[22%] object-cover", className)} />
{:else}
  <Icon aria-hidden="true" class={cn("shrink-0", className)} color={lookColor(project)} strokeWidth={1.75} />
{/if}
