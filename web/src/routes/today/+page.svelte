<script lang="ts">
import TaskList from "#lib/features/tasks/TaskList.svelte";
</script>

<svelte:head><title>Today · localagent</title></svelte:head>
<TaskList title="Today" scope={{ list: "today" }} />
