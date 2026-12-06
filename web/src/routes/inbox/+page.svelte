<script lang="ts">
import TaskList from "#lib/features/tasks/TaskList.svelte";
</script>

<svelte:head><title>Inbox · localagent</title></svelte:head>
<TaskList title="Inbox" scope={{ list: "inbox" }} />
