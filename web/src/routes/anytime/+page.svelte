<script lang="ts">
import TaskList from "#lib/features/tasks/TaskList.svelte";
</script>

<svelte:head><title>Anytime · localagent</title></svelte:head>
<TaskList title="Anytime" scope={{ list: "anytime" }} />
