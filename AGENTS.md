# AGENTS.md

## Commands

```bash
make build      # release Rust binary and Svelte app
cargo build     # development gateway only
make test       # Rust + Bun
cargo test checkin
# End to end against a real smelt. Run after changing the pinned smelt revision.
SMELT_BIN=/path/to/smelt cargo test --test smelt -- --ignored
make lint       # rustfmt, Clippy, type checks and Biome
make fmt

# Frontend dev server (hot reload, proxies to the gateway on :18791;
# set LOCALAGENT_URL to use another gateway)
cd web && bun run dev

# Frontend build
cd web && bun run build

# Frontend lint (type check + biome)
cd web && bun run lint

# Frontend format
cd web && bun run format

# Deploy: core builds the image from main on Forgejo and restarts the
# service within a minute (roles/forgejo-deploy in remote-configs)
git push forgejo main
```

User docs live in `docs/` (see README.md). When behavior changes, update the
matching page in `docs/guide/`, `docs/agent.md` or `docs/config.md`.

## Architecture

`src/main.rs` dispatches `gateway`, `agent` (REPL or `-m`), `checkin`,
and the optional `node` process. `LOCALAGENT_HOME` defaults to
`.localagent`. See `src/config.rs` and `docs/config.md` for settings.

- `src/nodes/`: authenticated outbound connections, routing and worker launches.
  Node mode reads `node.json` without opening the gateway's `App`.
- `src/coding/`: typed tools for live smelt sessions. `smelt.rs` is the node's
  side, on the `smelt-control` client; the rest runs in the gateway.
  `session.rs` is what nodes report, so keep private data out of it. `record.rs`
  stores what the gateway follows and commits each notice with it. Keep human
  confirmations separate from signing smelt permission decisions, and the
  approval seed out of node messages. One monitor per connected node reconciles
  watches, submissions and interrupted launches. Pin `smelt-sdk` and
  `smelt-control` to the same revision. Never forward arbitrary RPC from a node
  link.
- `src/gateway.rs`: Axum HTTP and SSE, serving the SPA from `build/web`.
  Keep the wire contract aligned with `web/src/lib/api`.
- `src/agent.rs`: smelt turn budgets, owned history, activity, memory flush
  during compaction and shared chat/voice context. `prompts/` is compiled into the binary.
- `src/tools.rs`: schema-derived SDK tools. File operations use a capability
  rooted at `workspace`. Check-ins only get a terminal decision tool.
- `src/store.rs`: SQLite transactions and change notifications. Keep SDK
  history separate from the user-visible chat timeline.
- `src/planning/`: typed resources over one relational SQLite schema
  (`schema.sql`), shared by Axum handlers (`routes.rs`) and the agent's batch
  tools (`tools.rs`). Tags, tasks, calendars with entries (events and time
  blocks, RFC 5545 recurrence with per-occurrence overrides), habits with days
  off, and links. Order is a fractional-index `rank` (`rank.rs`, matching the
  web's `fractional-indexing`). Moments are UTC ms, days `YYYY-MM-DD`;
  `time.rs` converts between them. `sync/` imports iCalendar from `.ics`
  feeds, files and CalDAV (read-only). Preserve optimistic client IDs.
- `src/checkin.rs`: stateless decisions, daily budget and citation checks.
- `src/schedule.rs`: independent reminder, scheduled relay and check-in loops.
  Commit delivery and its checkpoint together; only notify after commit.
- `src/media.rs`, `src/voice.rs`, `src/push.rs`: uploads, image jobs,
  speech integrations, duplex voice and browser notifications.
  `voice/requests.rs` builds every frame the voice engine reads or speaks. The
  engine hangs up on a frame it rejects, so tests use the equally strict
  `Engine`. Only `voice/consent.rs` decides what counts as a spoken yes.
  `voice/handoff.rs` has the agent's model catch requests the voice model missed.
- `src/tests.rs`: mock provider and gateway tests. Use isolated data directories.

The SvelteKit frontend lives in `web/`. Use Bun, Biome and the static adapter.
