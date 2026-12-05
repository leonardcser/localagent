<script lang="ts">
import TasksView from "#lib/features/tasks/TasksView.svelte";
</script>

<svelte:head><title>Anytime · localagent</title></svelte:head>
<TasksView title="Anytime" scope={{ list: "anytime" }} />
