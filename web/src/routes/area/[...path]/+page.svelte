<script lang="ts">
import { page } from "$app/state";
import TaskList from "#lib/features/tasks/TaskList.svelte";

let parts = $derived((page.params.path ?? "").split("/").filter(Boolean));
let area = $derived(parts.join("::"));
</script>

<svelte:head><title>{parts.at(-1)} · localagent</title></svelte:head>
<TaskList title={parts.join(" / ")} scope={{ area }} />
