<script lang="ts">
import TaskList from "#lib/features/tasks/TaskList.svelte";
</script>

<svelte:head><title>Logbook · localagent</title></svelte:head>
<TaskList title="Logbook" scope={{ list: "logbook" }} />
