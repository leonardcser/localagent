# Stage 1: Build web frontend
FROM docker.io/oven/bun:1.4 AS web-builder

WORKDIR /src/web
COPY web/package.json web/bun.lock ./
RUN --mount=type=cache,target=/root/.bun/install/cache bun install --frozen-lockfile
COPY web/ ./
RUN bun run build

# Stage 2: Build Go binary
FROM docker.io/library/golang:1.27-alpine AS builder

WORKDIR /src

COPY go.mod go.sum ./
RUN --mount=type=cache,target=/go/pkg/mod go mod download

COPY . .
COPY --from=web-builder /src/pkg/webchat/static/ ./pkg/webchat/static/
ARG VERSION=dev
RUN --mount=type=cache,target=/go/pkg/mod --mount=type=cache,target=/root/.cache/go-build \
    CGO_ENABLED=0 go build -ldflags "-X main.version=${VERSION}" -o /src/build/localagent ./cmd

# Stage 3: Runtime
FROM docker.io/library/alpine:3.25

RUN apk add --no-cache ca-certificates tzdata \
    && addgroup -g 1000 localagent \
    && adduser -u 1000 -G localagent -D -h /home/localagent localagent

HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
  CMD wget -q --spider http://localhost:18790/health || exit 1

COPY --from=builder /src/build/localagent /usr/local/bin/localagent

USER localagent

EXPOSE 18790 18791

ENTRYPOINT ["localagent"]
CMD ["gateway"]
