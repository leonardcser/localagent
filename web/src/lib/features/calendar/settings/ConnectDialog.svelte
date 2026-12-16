<script lang="ts">
import { untrack } from "svelte";
import type { Account, RemoteCalendar } from "#lib/api/types.ts";
import { markColor } from "#lib/features/areas/areaColor.ts";
import { calendars } from "#lib/stores/calendars.svelte.ts";
import Button from "#lib/ui/Button.svelte";
import Checkbox from "#lib/ui/Checkbox.svelte";
import Dialog from "#lib/ui/Dialog.svelte";
import Field from "#lib/ui/Field.svelte";
import Input from "#lib/ui/Input.svelte";
import Spinner from "#lib/ui/Spinner.svelte";
import { calendarHue } from "../calendarColor.ts";

/**
 * Signs in to iCloud (or another CalDAV server) and picks calendars to show.
 * With an account, skips the sign-in and offers its calendars not added yet.
 */
let {
  open = $bindable(false),
  account: connected,
}: { open?: boolean; account?: Account } = $props();
const formId = $props.id();

const ICLOUD = "https://caldav.icloud.com";
let server = $state(ICLOUD);
let username = $state("");
let password = $state("");
let account = $state<Account | undefined>(untrack(() => connected));
let offered = $state<RemoteCalendar[] | null>(null);
let chosen = $state(new Set<string>());
let busy = $state(false);
let error = $state("");

let added = $derived(
  new Set(
    calendars.all
      .filter((c) => c.accountId && c.accountId === account?.id)
      .map((c) => c.url),
  ),
);
let fresh = $derived((offered ?? []).filter((c) => !added.has(c.url)));

$effect(() => {
  if (connected && !offered) void list(connected);
});

async function list(a: Account) {
  busy = true;
  try {
    show(await calendars.remoteCalendars(a.id));
  } catch (err) {
    error = err instanceof Error ? err.message : String(err);
  }
  busy = false;
}

function show(found: RemoteCalendar[]) {
  offered = found;
  chosen = new Set(found.filter((c) => !added.has(c.url)).map((c) => c.url));
}

async function signIn() {
  busy = true;
  error = "";
  try {
    const res = await calendars.connect({
      server: server.trim() || undefined,
      username: username.trim(),
      password,
    });
    account = res.account;
    password = "";
    show(res.calendars);
  } catch (err) {
    error = err instanceof Error ? err.message : String(err);
  }
  busy = false;
}

function toggle(url: string, on: boolean) {
  const next = new Set(chosen);
  if (on) next.add(url);
  else next.delete(url);
  chosen = next;
}

async function addChosen() {
  if (!account) return;
  busy = true;
  for (const c of fresh.filter((c) => chosen.has(c.url)))
    await calendars.add({
      name: c.name,
      hue: c.hue,
      url: c.url,
      accountId: account.id,
    });
  busy = false;
  open = false;
}
</script>

{#snippet actions()}
  {#if !offered}
    <Button variant="primary" type="submit" form={formId} disabled={busy || !username.trim() || !password}>
      {busy ? "Signing in…" : "Sign in"}
    </Button>
  {:else if fresh.length}
    <Button variant="primary" disabled={busy || !chosen.size} onclick={addChosen}>
      Add {chosen.size} {chosen.size === 1 ? "calendar" : "calendars"}
    </Button>
  {:else}
    <Button onclick={() => (open = false)}>Done</Button>
  {/if}
{/snippet}

<!-- A connected account skips the sign-in: no actions while its list loads. -->
<Dialog bind:open title={offered ? "Choose calendars" : "Connect iCloud"} footer={offered || !connected ? actions : undefined}>
  {#if !offered}
    <form id={formId} class="flex flex-col gap-4" onsubmit={(e) => { e.preventDefault(); void signIn(); }}>
      {#if busy && connected}
        <div class="flex justify-center py-6"><Spinner /></div>
      {:else if !connected}
        <p class="text-fg-muted">
          Your iCloud calendars show here read-only and stay in sync. iCloud needs an app-specific password:
          sign in at <a href="https://appleid.apple.com" target="_blank" rel="noreferrer" class="text-accent hover:underline">appleid.apple.com</a>,
          open Sign-In and Security, then App-Specific Passwords, and create one for localagent.
        </p>
        <Field label="Apple ID">
          <Input bind:value={username} type="email" autocomplete="username" placeholder="name@icloud.com" required autofocus />
        </Field>
        <Field label="App-specific password">
          <Input bind:value={password} type="password" autocomplete="off" placeholder="xxxx-xxxx-xxxx-xxxx" required />
        </Field>
        <Field label="Server" hint="Keep the iCloud server, or use another CalDAV server.">
          <Input bind:value={server} type="url" placeholder={ICLOUD} />
        </Field>
      {/if}
      {#if error}<p class="text-sm text-danger" role="alert">{error}</p>{/if}
    </form>
  {:else if fresh.length}
    <div class="flex flex-col gap-4">
      <p class="text-fg-muted">Pick the calendars to show. You can hide or remove them later.</p>
      <div class="flex flex-col divide-y divide-border rounded-lg border border-border">
        {#each fresh as c (c.url)}
          <label class="flex min-h-12 cursor-pointer items-center gap-3 px-3">
            <Checkbox checked={chosen.has(c.url)} label={c.name} onchange={(on) => toggle(c.url, on)} />
            <span class="size-2.5 shrink-0 rounded-full" style:background={markColor(calendarHue(c))}></span>
            <span class="min-w-0 flex-1 truncate">{c.name}</span>
          </label>
        {/each}
      </div>
    </div>
  {:else}
    <p class="text-fg-muted">All calendars of {account?.username} are added already.</p>
  {/if}
</Dialog>
