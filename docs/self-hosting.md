# Self-hosting

## Build

Install stable Rust, Bun, a C/C++ compiler, CMake, pkg-config and the OpenSSL
and libcurl development headers.

If the pinned smelt revision (`ae9ab7d27`) is not yet on GitHub, prefetch it
from a sibling smelt checkout that contains that commit:

```bash
GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0="url.file://$(realpath ../smelt).insteadOf" \
  GIT_CONFIG_VALUE_0=https://github.com/leonardcser/smelt.git \
  CARGO_NET_GIT_FETCH_WITH_CLI=true cargo fetch --locked
```

Then build and run from the project root:

```bash
make build
./target/release/localagent gateway  # http://127.0.0.1:18791
```

## Container

The `Containerfile` builds the app and runs `localagent gateway` on port
18791. Mount a writable volume at `/home/localagent/.localagent` and publish
the port to loopback only.

## Security

- The gateway is single-user and has no login. Keep it on loopback or behind
  an authenticated reverse proxy that preserves the `Host` header.
- Agents can write workspace files and change planner data. Only connect
  trusted model providers. Models get no direct shell access. An optional
  [coding node](config.md#coding-nodes) can submit instructions to coding
  agents with their own tool permissions. Protect both chat and the decision
  endpoint with the same user authentication.
- CalDAV passwords are stored in the gateway's database.
- Keep `vapid.pem` outside the agent workspace.

See [Configuration](config.md) for settings.
