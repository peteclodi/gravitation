# Gravitation - Makefile

SHELL := /bin/bash
export PATH := $(HOME)/.cargo/bin:$(PATH)
.DEFAULT_GOAL := help

.PHONY: help list-targets completion check-ports install-hooks setup-ssl \
	install \
	dev-web run-desktop \
	config-bug-smasher sync-bug-smasher wasm-build build-web build-desktop build-android-so \
	test \
	lint typecheck format format-check check \
	stage-downloads deploy deploy-web deploy-downloads \
	clean

##@ General

help: ## Show this grouped list of targets
	@awk 'BEGIN {FS = ":.*## *"; printf "\n\033[1mGravitation\033[0m — Available Targets\n"} \
		/^[a-zA-Z0-9_.-]+:.*##/ { printf "  \033[36m%-20s\033[0m %s\n", $$1, $$2 } \
		/^##@/ { printf "\n\033[1m%s\033[0m\n", substr($$0, 5) }' $(MAKEFILE_LIST)
	@echo ""

list-targets: ## Print all target names (for shell completion)
	@awk -F: '/^[a-zA-Z0-9_.-]+:.*##/ { print $$1 }' $(MAKEFILE_LIST)

completion: ## Output bash target completion script (eval "$(make -s completion)")
	@printf '%s\n' \
		'_make_target_completion() {' \
		'  local cur dir="." file="" i' \
		'  cur="$${COMP_WORDS[COMP_CWORD]}"' \
		'  for ((i=1; i<COMP_CWORD; i++)); do' \
		'    case "$${COMP_WORDS[i]}" in' \
		'      -C|--directory) dir="$${COMP_WORDS[i+1]}"; ((i++)) ;;' \
		'      -f|--file|--makefile) file="$${COMP_WORDS[i+1]}"; ((i++)) ;;' \
		'    esac' \
		'  done' \
		'  if [[ -z "$$file" ]]; then' \
		'    for cand in GNUmakefile makefile Makefile; do' \
		'      if [[ -f "$$dir/$$cand" ]]; then file="$$dir/$$cand"; break; fi' \
		'    done' \
		'  elif [[ "$$file" != /* ]]; then' \
		'    file="$$dir/$$file"' \
		'  fi' \
		'  [[ -f "$$file" ]] || return 0' \
		'  local targets' \
		'  targets=$$(awk -F: '\''/^[a-zA-Z0-9_.-]+:([^=]|$$)/ && $$1 !~ /^\./ { print $$1 }'\'' "$$file")' \
		'  COMPREPLY=( $$(compgen -W "$$targets" -- "$$cur") )' \
		'}' \
		'complete -F _make_target_completion make'

##@ Setup

install: ## Install npm dependencies
	npm ci

setup-ssl: ## Generate local HTTPS certificates via mkcert into .certs/
	./scripts/setup-ssl.sh

install-hooks: ## Configure native Git hooks (.githooks/pre-commit)
	git config core.hooksPath .githooks && chmod +x .githooks/pre-commit

check-ports: ## Verify ports.json has no collisions or range violations
	node scripts/verify-ports.mjs

##@ Development

dev-web: ## Start web dev server
	npm run start --workspace=@gravitation/web

run-desktop: ## Run native desktop app (release)
	cargo run -p gravitation-desktop --release

##@ Build

config-bug-smasher: ## Generate apps/web/public/bug-smasher-config.json from env or .env.local
	npm run config:bug-smasher

sync-bug-smasher: ## Sync vendored Bug Smasher SDKs from BUG_SMASHER_REPO_DIR
	npm run sync:bug-smasher

wasm-build: ## Build Rust/WASM engine package
	RUSTFLAGS="-C target-feature=+simd128" wasm-pack build crates/gravitation-wasm --target web --release --out-dir pkg

build-web: ## Build web app
	npm run build:web

build-desktop: ## Build native desktop app (release)
	cargo build -p gravitation-desktop --release

build-android-so: ## Build Android native shared libraries
	cargo ndk -P 26 -t arm64-v8a -t armeabi-v7a -t x86_64 -o apps/android-native/android/app/src/main/jniLibs build --release -p gravitation-android

##@ Testing

test: ## Run Cargo and Vitest tests
	cargo test --workspace --release
	npm run test

##@ Quality

lint: ## Run clippy and ESLint
	cargo clippy --workspace --all-targets -- -D warnings
	npm run lint

typecheck: ## Run Rust and TypeScript type checking
	cargo check --workspace --all-targets
	cargo check -p gravitation-core -p gravitation-sim -p gravitation-wasm --target wasm32-unknown-unknown
	npm run typecheck

format: ## Format Rust and TypeScript files
	cargo fmt --all
	npm run format

format-check: ## Check Rust and TypeScript formatting
	cargo fmt --all -- --check
	npm run format:check

check: lint typecheck test format-check build-web ## Run lint, typecheck, test, format-check, and build-web

##@ Deployment

stage-downloads: ## Stage downloadable release artifacts
	node scripts/stage-downloads.mjs

deploy: ## Build WASM + web and deploy web hosting
	npm run deploy

deploy-web: ## Deploy Firebase web hosting
	npm run deploy:web

deploy-downloads: ## Deploy Firebase downloads hosting
	npm run deploy:downloads

##@ Cleanup

clean: ## Remove web and WASM build artifacts
	rm -rf apps/web/dist apps/web/.angular crates/gravitation-wasm/pkg
