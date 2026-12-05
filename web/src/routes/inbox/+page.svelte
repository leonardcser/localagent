<script lang="ts">
import TasksView from "#lib/features/tasks/TasksView.svelte";
</script>

<svelte:head><title>Inbox · localagent</title></svelte:head>
<TasksView title="Inbox" scope={{ list: "inbox" }} />
