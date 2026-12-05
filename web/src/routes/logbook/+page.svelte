<script lang="ts">
import TasksView from "#lib/features/tasks/TasksView.svelte";
</script>

<svelte:head><title>Logbook · localagent</title></svelte:head>
<TasksView title="Logbook" scope={{ list: "logbook" }} />
