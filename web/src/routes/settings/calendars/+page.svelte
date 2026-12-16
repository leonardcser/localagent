<script lang="ts">
import ArrowLeft from "@lucide/svelte/icons/arrow-left";
import CalendarPlus from "@lucide/svelte/icons/calendar-plus";
import Cloud from "@lucide/svelte/icons/cloud";
import Ellipsis from "@lucide/svelte/icons/ellipsis";
import FileDown from "@lucide/svelte/icons/file-down";
import LogOut from "@lucide/svelte/icons/log-out";
import Plus from "@lucide/svelte/icons/plus";
import Rss from "@lucide/svelte/icons/rss";
import { onMount } from "svelte";
import type { Account, Calendar } from "#lib/api/types.ts";
import CalendarEditor from "#lib/features/calendar/settings/CalendarEditor.svelte";
import CalendarRow from "#lib/features/calendar/settings/CalendarRow.svelte";
import ConnectDialog from "#lib/features/calendar/settings/ConnectDialog.svelte";
import ImportDialog from "#lib/features/calendar/settings/ImportDialog.svelte";
import SubscribeDialog from "#lib/features/calendar/settings/SubscribeDialog.svelte";
import { hostOf } from "#lib/features/calendar/settings/sync.ts";
import { calendars } from "#lib/stores/calendars.svelte.ts";
import { entries } from "#lib/stores/entries.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import ConfirmDialog from "#lib/ui/ConfirmDialog.svelte";
import IconButton from "#lib/ui/IconButton.svelte";
import List from "#lib/ui/List.svelte";
import ListSection from "#lib/ui/ListSection.svelte";
import Menu from "#lib/ui/Menu.svelte";
import MenuItem from "#lib/ui/MenuItem.svelte";
import Page from "#lib/ui/Page.svelte";

type Open =
  | { kind: "edit"; calendar?: Calendar }
  | { kind: "subscribe" }
  | { kind: "connect"; account?: Account }
  | { kind: "import" }
  | { kind: "delete"; calendar: Calendar }
  | { kind: "disconnect"; account: Account };

let dialog = $state<Open | null>(null);
let now = $state(Date.now());
let busy = $state(false);
let local = $derived(calendars.list.filter((c) => c.source === "local"));
let feeds = $derived(calendars.list.filter((c) => c.source === "ics"));

onMount(() => {
  void calendars.load();
  const timer = setInterval(() => (now = Date.now()), 30_000);
  return () => clearInterval(timer);
});

function accountName(a: Account) {
  return hostOf(a.server).endsWith("icloud.com") ? "iCloud" : hostOf(a.server);
}

/** Closes the dialog shown, for its `open` binding. */
function close(open: boolean) {
  if (!open) dialog = null;
}

async function confirm() {
  if (dialog?.kind !== "delete" && dialog?.kind !== "disconnect") return;
  busy = true;
  const done =
    dialog.kind === "delete"
      ? await calendars.remove(dialog.calendar.id)
      : await calendars.disconnect(dialog.account.id);
  busy = false;
  if (!done) return;
  void entries.refresh();
  dialog = null;
}
</script>

<svelte:head><title>Calendars · localagent</title></svelte:head>

{#snippet rows(list: Calendar[])}
  <List label="Calendars">
    {#each list as c (c.id)}
      <CalendarRow
        calendar={c}
        {now}
        onedit={() => (dialog = { kind: "edit", calendar: c })}
        ondelete={() => (dialog = { kind: "delete", calendar: c })}
      />
    {/each}
  </List>
{/snippet}

<Page title="Calendars">
  {#snippet leading()}
    <a href="/settings" aria-label="Back to settings" class="-ml-2 flex size-10 items-center justify-center rounded-lg hover:bg-hover"><ArrowLeft class="size-5" /></a>
  {/snippet}
  {#snippet actions()}
    <Menu>
      {#snippet trigger({ props })}
        <Button {...props} icon={Plus} variant="primary" aria-label="Add a calendar"><span class="max-sm:hidden">Add</span></Button>
      {/snippet}
      <MenuItem icon={CalendarPlus} label="New calendar" onSelect={() => (dialog = { kind: "edit" })} />
      <MenuItem icon={Rss} label="Subscribe to a calendar" onSelect={() => (dialog = { kind: "subscribe" })} />
      <MenuItem icon={Cloud} label="Connect iCloud" onSelect={() => (dialog = { kind: "connect" })} />
      <MenuItem icon={FileDown} label="Import an .ics file" onSelect={() => (dialog = { kind: "import" })} />
    </Menu>
  {/snippet}

  {#if calendars.loaded}
    <ListSection title="On this device" count={local.length}>
      {@render rows(local)}
    </ListSection>

    {#each calendars.accounts as a (a.id)}
      {@const list = calendars.list.filter((c) => c.accountId === a.id)}
      <ListSection title="{accountName(a)} · {a.username}" count={list.length || undefined}>
        {#snippet actions()}
          <Button size="sm" onclick={() => (dialog = { kind: "connect", account: a })}>Add calendars</Button>
          <Menu>
            {#snippet trigger({ props })}<IconButton {...props} size="sm" icon={Ellipsis} label="More for {a.username}" />{/snippet}
            <MenuItem icon={LogOut} label="Remove account" danger onSelect={() => (dialog = { kind: "disconnect", account: a })} />
          </Menu>
        {/snippet}
        {#if list.length}
          {@render rows(list)}
        {:else}
          <p class="px-gutter text-sm text-fg-muted">No calendars of this account are shown yet.</p>
        {/if}
      </ListSection>
    {/each}

    {#if feeds.length}
      <ListSection title="Subscriptions" count={feeds.length}>
        {@render rows(feeds)}
      </ListSection>
    {/if}

    {#if !calendars.accounts.length && !feeds.length}
      <p class="px-gutter text-sm text-fg-muted">
        Add your iCloud calendars or subscribe to a calendar link to see those events here, read-only and kept in sync.
      </p>
    {/if}
  {/if}
</Page>

{#if dialog?.kind === "edit"}
  <CalendarEditor bind:open={() => true, close} calendar={dialog.calendar} />
{:else if dialog?.kind === "subscribe"}
  <SubscribeDialog bind:open={() => true, close} />
{:else if dialog?.kind === "connect"}
  <ConnectDialog bind:open={() => true, close} account={dialog.account} />
{:else if dialog?.kind === "import"}
  <ImportDialog bind:open={() => true, close} />
{/if}

{#if dialog?.kind === "disconnect"}
  <ConfirmDialog
    bind:open={() => true, close}
    title="Remove account?"
    message="Its calendars and their events leave localagent. They stay in {accountName(dialog.account)}."
    action="Remove account"
    {busy}
    onconfirm={confirm}
  />
{:else if dialog?.kind === "delete"}
  {@const owned = dialog.calendar.source === "local"}
  <ConfirmDialog
    bind:open={() => true, close}
    title="{owned ? 'Delete' : 'Remove'} {dialog.calendar.name}?"
    message={owned ? "Its events are deleted too. This can't be undone." : "Its events leave localagent. The calendar itself stays where it comes from."}
    action={owned ? "Delete" : "Remove"}
    {busy}
    onconfirm={confirm}
  />
{/if}
