# Stage 1: Build web frontend
FROM docker.io/oven/bun:1.4 AS web-builder

WORKDIR /src/web
COPY web/package.json web/bun.lock ./
RUN --mount=type=cache,target=/root/.bun/install/cache bun install --frozen-lockfile
COPY web/ ./
RUN bun run build

FROM docker.io/library/rust:slim-bookworm AS builder
WORKDIR /src
RUN apt-get update && apt-get install -y --no-install-recommends git ca-certificates pkg-config libssl-dev libcurl4-openssl-dev cmake make g++
COPY Cargo.toml Cargo.lock ./
COPY src/ src/
COPY prompts/ prompts/
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/src/target \
    cargo build --locked --release && cp target/release/localagent /usr/local/bin/localagent

FROM docker.io/library/debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates tzdata libcurl4 && rm -rf /var/lib/apt/lists/* \
    && useradd --uid 1000 --create-home localagent
COPY --from=builder /usr/local/bin/localagent /usr/local/bin/localagent
WORKDIR /home/localagent
COPY --from=web-builder /src/build/web/ build/web/
USER localagent
ENV LOCALAGENT_LISTEN=0.0.0.0:18791
EXPOSE 18791

ENTRYPOINT ["localagent"]
CMD ["gateway"]
