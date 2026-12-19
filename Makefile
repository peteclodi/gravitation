SHELL := /bin/bash
export PATH := $(HOME)/.cargo/bin:$(PATH)

.PHONY: wasm-build build-web build-desktop sync-mobile lint typecheck test format format-check check

wasm-build:
	RUSTFLAGS="-C target-feature=+simd128" wasm-pack build crates/gravitation-wasm --target web --release --out-dir pkg

build-web:
	npm run build:web

build-desktop:
	npm run build:desktop

sync-mobile:
	npm run sync:mobile

lint:
	cargo clippy --workspace --all-targets -- -D warnings
	npm run lint

typecheck:
	cargo check --workspace --all-targets
	cargo check --workspace --target wasm32-unknown-unknown
	npm run typecheck

test:
	cargo test --workspace --release
	npm run test

format:
	cargo fmt --all
	npm run format

format-check:
	cargo fmt --all -- --check
	npm run format:check

check: lint typecheck test format-check build-web
