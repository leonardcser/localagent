# localagent

A personal AI agent with a web app for chat, tasks, a calendar, links and
images. A Go gateway talks to any OpenAI-compatible LLM (local Ollama by
default) and serves the web app.

![The calendar week view](docs/screenshot.png)

## Quick start

```bash
make build                       # web app + Go binary in build/
./build/localagent-* onboard     # writes ~/.localagent/config.json
./build/localagent-* gateway     # web app on http://127.0.0.1:18791
```

Other commands: `agent -m "hello"` (one message from the CLI), `agent` (a
REPL), `status` and `version`. Add `--debug` for verbose logs.

## Config

`~/.localagent/config.json` sets the LLM provider and model, the ports, the
tools, the heartbeat and the web chat. `LOCALAGENT_*` environment variables
override it. All data (SQLite, sessions, uploads) lives in `~/.localagent`.

## Development

```bash
go run ./cmd gateway       # backend on :18791
cd web && bun run dev      # web app with hot reload, proxies to the gateway
go test ./...              # Go tests
make lint                  # go vet + deadcode
cd web && bun run lint     # type check + Biome
```

Set `LOCALAGENT_URL` to point the web dev server at another gateway.

## Deploy

Push to `main` on the `forgejo` remote. Core builds the container image and
restarts the service within a minute (see `roles/forgejo-deploy` in
remote-configs).

See [AGENTS.md](AGENTS.md) for the architecture.

## Acknowledgements

Inspired by [picoclaw](https://github.com/sipeed/picoclaw).
