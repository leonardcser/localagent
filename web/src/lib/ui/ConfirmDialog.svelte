<script lang="ts">
import Button from "./Button.svelte";
import Dialog from "./Dialog.svelte";

let {
  open = $bindable(false),
  title,
  message,
  action,
  danger = true,
  busy = false,
  onconfirm,
}: {
  open?: boolean;
  /** The question: "Delete Water?" */
  title: string;
  /** What happens, and whether it can be undone. */
  message: string;
  /** The confirming button: "Delete habit". */
  action: string;
  danger?: boolean;
  busy?: boolean;
  onconfirm: () => void;
} = $props();
</script>

<!-- Asks before something that can't be taken back. -->
<Dialog bind:open {title} size="sm" dismissible={false}>
  <p class="text-fg-muted [overflow-wrap:anywhere]">{message}</p>
  {#snippet footer()}
    <Button onclick={() => (open = false)}>Cancel</Button>
    <Button variant={danger ? "danger" : "primary"} disabled={busy} onclick={onconfirm}>{action}</Button>
  {/snippet}
</Dialog>
