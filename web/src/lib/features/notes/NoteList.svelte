<script lang="ts">
import type { Note } from "#lib/api/types.ts";
import List from "#lib/ui/List.svelte";
import NoteRow from "./NoteRow.svelte";

let {
  list,
  label,
  hideProject = false,
}: {
  list: Note[];
  label: string;
  /** Rows leave out the project the page is about. */
  hideProject?: boolean;
} = $props();
</script>

<List {label}>
  {#each list as note (note.id)}<NoteRow {note} {hideProject} />{/each}
</List>
