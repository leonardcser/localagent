.PHONY: build web-build web-deps test lint fmt run clean

build: web-build
	cargo build --release --locked

web-deps:
	cd web && bun install --frozen-lockfile

web-build: web-deps
	cd web && bun run build

test: web-deps
	cargo test --locked
	cd web && bun run test

lint: web-deps
	cargo fmt --check
	cargo clippy --locked --all-targets -- -D warnings
	cd web && bun run lint

fmt:
	cargo fmt
	cd web && bun run format

run: web-build
	cargo run --locked -- $(ARGS)

clean:
	cargo clean
	rm -rf build
