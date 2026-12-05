<script lang="ts">
import TasksView from "#lib/features/tasks/TasksView.svelte";
</script>

<svelte:head><title>Today · localagent</title></svelte:head>
<TasksView title="Today" scope={{ list: "today" }} />
