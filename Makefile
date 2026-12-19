SHELL := /bin/bash
export PATH := $(HOME)/.cargo/bin:$(PATH)

.PHONY: wasm-build build-web build-desktop build-android-so lint typecheck test format format-check check

wasm-build:
	RUSTFLAGS="-C target-feature=+simd128" wasm-pack build crates/gravitation-wasm --target web --release --out-dir pkg

build-web:
	npm run build:web

build-desktop:
	cargo build -p gravitation-desktop --release

build-android-so:
	cargo ndk -P 26 -t arm64-v8a -t armeabi-v7a -t x86_64 -o apps/android-native/android/app/src/main/jniLibs build --release -p gravitation-android

lint:
	cargo clippy --workspace --all-targets -- -D warnings
	npm run lint

typecheck:
	cargo check --workspace --all-targets
	cargo check -p gravitation-core -p gravitation-sim -p gravitation-wasm --target wasm32-unknown-unknown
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
