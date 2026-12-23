# Configuration

## Data directory

`LOCALAGENT_HOME` defaults to `.localagent` in the working directory. Start
with a fresh directory. It holds `config.json`, `localagent.sqlite`, uploads,
voice call timelines in `calls`, and a `workspace` for memory and skills. Run one gateway per data directory.

## config.json

```json
{
  "listen": "127.0.0.1:18791",
  "api_base": "http://127.0.0.1:11434/v1",
  "provider": "openai-compatible",
  "model": "llama3.2:latest",
  "key_env": "",
  "max_iterations": 20,
  "max_tokens": 8192,
  "temperature": 0.7,
  "active_hours": [8, 22],
  "checkin_minutes": 0,
  "max_daily_messages": 3
}
```

`LOCALAGENT_LISTEN`, `LOCALAGENT_API_BASE` and `LOCALAGENT_MODEL` override
these values.

- `key_env`: for authenticated providers, the name of the environment variable
  that holds the key.
- `max_iterations`: model rounds per turn, not counting transport retries,
  context recovery and summaries.
- `context_window`: your model's context size in tokens. Compaction starts at
  75% of it, and between chat turns at 50%. Without it, the threshold is 16,384
  estimated prompt tokens.
- `checkin_minutes`: interval between check-ins. `0` turns them off.
- `active_hours`: the local hours when check-ins may run.
- `max_daily_messages`: cap on delivered check-ins per day. Skips and
  reminders don't count.

## Reminders

Reminders use the gateway's local timezone. A task reminder counts back from
its planned time. Date-only tasks are planned at 06:00 and only take reminders
of a day or more. An event reminder counts back from its start.

Scheduled events relay the saved message without running tools.

## Optional services

These keys take objects with `url`, `key_env`, `model` and `user`:

- `image`: image service base URL and default generation model.
- `pdf`, `stt`: multipart upload endpoints. For live dictation, proxy WebSocket
  upgrades on `/api/transcribe` as well as POST uploads. The gateway sends
  WAV clips of up to about 20 seconds to `stt` and expects a JSON `text` field. The gateway detects
  speech with Earshot on the CPU. The same endpoint accepts WebM or MP4
  backups if streaming fails. The browser starts a new file after 10 minutes
  or 12 MiB, whichever comes first.
  With a connected [coding node](#coding-nodes), `stt` uploads also carry up to
  12 live project names in the standard `prompt` field, to help spell them.
- `tts`: OpenAI speech endpoint. `user` is the voice.
- `voice.url`: trusted AmphionLive 1.0 WebSocket endpoint, for example
  `ws://ai:8203/ws`. Use the 9B server in delegation mode with `--user-asr`
  for captions, `--continuation` for long calls and `--no-memory-tool`.
  The gateway sends microphone audio and agent results to this endpoint.
  PCM16 is 16 kHz up and 48 kHz down. The server selects the model and voice.
  When `stt.url` is configured, the gateway also sends completed speech
  segments to that endpoint to refine live captions. Use a trusted server
  supporting OpenAI multipart WAV uploads and `stream=true` transcription
  deltas, such as vLLM with Whisper Large V3. Set `stt.model` to select a model
  or leave it empty for the router default. Without `stt`, calls use native
  captions only. Calls need `--user-asr` to
  [confirm by voice](agent.md#confirm-by-voice). `tts` is for read-aloud, not
  live calls. The server must support spoken results (`result_speech` in
  `session.ready`).
- `location`: Home Assistant base URL, with the entity ID in `user`.

The gateway resumes queued image requests on restart. The image provider must
honor `Idempotency-Key` to avoid repeating a render after a crash.

## Coding nodes

Optional. Run `localagent gateway` as usual and `localagent node` on each
machine running smelt. The node opens an outbound WebSocket; it doesn't need
SSH, an incoming port, a planner database or a LocalAgent model. The standalone
`agent` and `checkin` modes don't connect to nodes.

1. Secure the [gateway](self-hosting.md#security) before connecting nodes.
   Generate a separate high-entropy key per machine (e.g. `openssl rand -hex 32`).
   Inject it as `LOCALAGENT_DEV_KEY` into just the gateway and node processes.
   Keep it outside workspaces, repositories and URLs. Restart both to rotate it.
2. Add this to the gateway's `config.json` and restart the gateway:

```json
{
  "nodes": {
    "dev": { "key_env": "LOCALAGENT_DEV_KEY", "allow_control": false }
  }
}
```

3. On the development machine, put this in `$LOCALAGENT_HOME/node.json`
   (`.localagent/node.json` by default):

```json
{
  "url": "wss://assistant.example.org/api/nodes/dev/v1",
  "key_env": "LOCALAGENT_DEV_KEY",
  "allow_control": false,
  "smelt": "/absolute/path/to/smelt"
}
```

4. Run the node under the same account and `XDG_RUNTIME_DIR` as smelt, which it
   reads directly. smelt must be compatible with the `smelt-control` revision in
   `Cargo.toml`. Listing sessions names each running smelt whose status the
   node can't read. Restart it after a smelt upgrade, or rebuild the node. The
   `smelt` executable is only used to launch workers; omit it otherwise. In a
   trusted conversation use `/control on`, launch with `--control`, or run a
   persistent `smelt --headless --control` worker. Check that
   `smelt session list` shows it.
   Then run `localagent node` in the foreground or as a user service.
   Ask the assistant to list coding sessions. A disconnected node reconnects
   automatically; it never replays commands. After updating the gateway, update and
   restart the node too: an older one refuses requests it doesn't know.

The path segment `dev` must match the configured node name (letters, digits,
`-`, `_`). The node uses public and system TLS roots, so a private LAN CA
can be installed in the node's trust store. Use a reverse proxy that forwards
WebSocket upgrades, `Authorization` and `X-LocalAgent-Control`. Only the exact
node WebSocket endpoint should use node bearer authentication instead of the
browser login. For local tests only, `ws://127.0.0.1:18791/api/nodes/dev/v1`
also works.

Both ends default to read-only, including token-consuming side questions.
Set `allow_control` to `true` **on both ends** and restart both to enable
[confirmed instructions](agent.md#coding-sessions). The node trusts the gateway
to collect each confirmation. A compromised gateway with control enabled could
submit prompts with your coding agent's permissions. Only opt in trusted sessions:
all locally controllable sessions are visible, and retrieved text may be stored
in LocalAgent history and sent to its model. No shell, plugin command or
permission-signing tool is exposed to the model.

### Launching workers

Enable control at both ends, set `smelt` to an absolute executable and add
`"projects": "/home/dev/dev"` to **node.json**. Each folder directly inside is a
project named after it, except hidden ones. New folders show up without a
restart. Link a project from elsewhere into the folder to include it. The node
accepts project names, never paths, arguments or environment overrides. The
folder isn't a sandbox: a session works with smelt's own permissions. Configure a
default model and credentials for smelt under the node account. A confirmed
launch runs `smelt --headless --control` in that directory. The node matches
its live child's PID once and uses the session ID thereafter.

Workers run independently of the gateway and the node. Existing live workers are
discovered on reconnect; LocalAgent doesn't restart them or stop them on
disconnect. systemd stops everything a service started along with it, so set
`KillMode=process` in the node's unit to keep workers running.
To retire an idle worker, ask LocalAgent to close its session or use
`smelt session stop <id>` locally. The node keeps
one small record per launch under `launches/` in its data directory. It binds
the launch ID to the project name and session ID, never the prompt. Launches prune
records older than 24 hours. Expired IDs cannot start another worker. Keep
the gateway and node clocks synchronized.

### Remote smelt permissions

Optional, independent of launch. Require an authenticated HTTPS proxy for the
browser API, including `/api/events` and `/api/coding/*`. Anyone with access
to those endpoints can see requests and authorize them. On the gateway, create
a dedicated Ed25519 seed per node in a private directory **outside** the agent
workspace and web root, e.g. `umask 077; openssl rand -hex 32 > dev.seed`.
Use `smelt control --public-key < dev.seed` on the trusted controller. Copy
only the resulting public key to the dev machine. Set
`smelt.settings.control_approver = "<public key>"` in trusted smelt config.
Never copy the seed to the node or pass it to a model.

On the gateway, add `"approval_key_file": "/absolute/private/path/dev.seed"`
to `nodes.dev` with control enabled at both ends. Restart the gateway and
workers. Pending requests trigger cards and optional Web Push. A signature
covers one choice and the request exactly as the card showed it, so smelt
refuses it if anything changed. Pending cards are
not chat history, but explicitly asking the assistant for request details can
send those details to its model. Without an approver a headless worker denies
operations that need confirmation.

## Web Push

Put a private P-256 VAPID key in `vapid.pem` in the data directory, outside the
agent workspace, and serve the app over HTTPS. Push delivery is best effort.
