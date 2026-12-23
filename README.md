# localagent

A personal AI agent with a web app for chat, tasks, habits, goals, a calendar,
links and images. One Rust process serves the SvelteKit app and runs agents
using the [smelt SDK](https://github.com/leonardcser/smelt). No external smelt
process is required for normal use. An optional [coding node](docs/config.md#coding-nodes)
connects chat and voice to live smelt sessions on another machine.

![The calendar week view](docs/screenshot.png)

## Quick start

Install stable Rust, Bun, a C/C++ compiler, CMake, pkg-config and the OpenSSL
and libcurl development headers. Then, from the project root:

```bash
make build
./target/release/localagent gateway  # http://127.0.0.1:18791
```

The planner works without a model. Chat needs a tool-capable model serving
streamed OpenAI-compatible completions, by default Ollama at
`http://127.0.0.1:11434/v1` with `llama3.2:latest`.

The gateway is single-user and has no login. Keep it on loopback or behind an
authenticated reverse proxy. See [Self-hosting](docs/self-hosting.md).

## Docs

- Using the app: [Today](docs/guide/today.md), [Tasks](docs/guide/tasks.md),
  [Habits](docs/guide/habits.md), [Goals](docs/guide/goals.md),
  [Projects and notes](docs/guide/projects.md),
  [Calendar](docs/guide/calendar.md), [Review](docs/guide/review.md). Press `?`
  in the app for keyboard shortcuts.
- [Planning with the agent](docs/agent.md)
- [Configuration](docs/config.md)
- [Self-hosting](docs/self-hosting.md)
- [Contributing and architecture](AGENTS.md)

## Acknowledgements

Inspired by [picoclaw](https://github.com/sipeed/picoclaw).
