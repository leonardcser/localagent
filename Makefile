.PHONY: all web-build build build-all clean test lint fmt deps run deploy help

# Build variables
BINARY_NAME=localagent
BUILD_DIR=build
CMD_DIR=cmd
MAIN_GO=$(CMD_DIR)/main.go

# Version
VERSION?=$(shell git describe --tags --always --dirty 2>/dev/null || echo "dev")
LDFLAGS=-ldflags "-X main.version=$(VERSION)"

# Deploy target (see remote-configs roles/localagent)
DEPLOY_HOST?=dev@core

# Go variables
GO?=go
GOFLAGS?=-v

# OS detection
UNAME_S:=$(shell uname -s)
UNAME_M:=$(shell uname -m)

ifeq ($(UNAME_S),Linux)
	PLATFORM=linux
	ifeq ($(UNAME_M),x86_64)
		ARCH=amd64
	else ifeq ($(UNAME_M),aarch64)
		ARCH=arm64
	else
		ARCH=$(UNAME_M)
	endif
else ifeq ($(UNAME_S),Darwin)
	PLATFORM=darwin
	ifeq ($(UNAME_M),x86_64)
		ARCH=amd64
	else ifeq ($(UNAME_M),arm64)
		ARCH=arm64
	else
		ARCH=$(UNAME_M)
	endif
else
	PLATFORM=$(UNAME_S)
	ARCH=$(UNAME_M)
endif

BINARY_PATH=$(BUILD_DIR)/$(BINARY_NAME)-$(PLATFORM)-$(ARCH)

all: build

## web-build: Build the Svelte SPA frontend
web-build:
	@echo "Building web frontend..."
	@cd web && bun install --frozen-lockfile && bun run build
	@echo "Web frontend built"

## build: Build the localagent binary for current platform
build: web-build
	@echo "Building $(BINARY_NAME) for $(PLATFORM)/$(ARCH)..."
	@mkdir -p $(BUILD_DIR)
	@CGO_ENABLED=0 $(GO) build $(GOFLAGS) $(LDFLAGS) -o $(BINARY_PATH) ./$(CMD_DIR)
	@ln -sf $(BINARY_NAME)-$(PLATFORM)-$(ARCH) $(BUILD_DIR)/$(BINARY_NAME)
	@echo "Build complete: $(BINARY_PATH)"

## build-all: Build for all platforms
build-all: web-build
	@echo "Building for multiple platforms..."
	@mkdir -p $(BUILD_DIR)
	CGO_ENABLED=0 GOOS=linux GOARCH=amd64 $(GO) build $(LDFLAGS) -o $(BUILD_DIR)/$(BINARY_NAME)-linux-amd64 ./$(CMD_DIR)
	CGO_ENABLED=0 GOOS=linux GOARCH=arm64 $(GO) build $(LDFLAGS) -o $(BUILD_DIR)/$(BINARY_NAME)-linux-arm64 ./$(CMD_DIR)
	CGO_ENABLED=0 GOOS=darwin GOARCH=arm64 $(GO) build $(LDFLAGS) -o $(BUILD_DIR)/$(BINARY_NAME)-darwin-arm64 ./$(CMD_DIR)
	@echo "All builds complete"

## clean: Remove build artifacts
clean:
	@rm -rf $(BUILD_DIR)
	@echo "Clean complete"

## test: Run tests
test:
	@$(GO) test ./...

## lint: Run go vet and deadcode
lint:
	@$(GO) vet ./...
	@deadcode ./...

## fmt: Format Go code
fmt:
	@gofmt -w .

## deps: Update dependencies
deps:
	@$(GO) get -u ./...
	@$(GO) mod tidy

## run: Build and run localagent
run: build
	@$(BUILD_DIR)/$(BINARY_NAME) $(ARGS)

## deploy: Build the committed HEAD on core and restart it
deploy:
	@git diff --quiet HEAD || echo "Uncommitted changes are not deployed."
	@git archive HEAD | ssh $(DEPLOY_HOST) localagent-build $(shell git describe --tags --always)
	@ssh $(DEPLOY_HOST) systemctl --user restart localagent
	@echo "Deployed $(shell git describe --tags --always) to $(DEPLOY_HOST)"

## help: Show this help message
help:
	@echo "localagent Makefile"
	@echo ""
	@echo "Usage: make [target]"
	@echo ""
	@echo "Targets:"
	@grep -E '^## ' $(MAKEFILE_LIST) | sed 's/## /  /'
	@echo ""
	@echo "Current Configuration:"
	@echo "  Platform: $(PLATFORM)/$(ARCH)"
	@echo "  Binary: $(BINARY_PATH)"
