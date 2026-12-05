<script lang="ts">
import { page } from "$app/state";
import TasksView from "#lib/features/tasks/TasksView.svelte";

let parts = $derived((page.params.path ?? "").split("/").filter(Boolean));
let area = $derived(parts.join("::"));
</script>

<svelte:head><title>{parts.at(-1)} · localagent</title></svelte:head>
<TasksView title={parts.join(" / ")} scope={{ area }} />
