# Gravitation

Interactive Newtonian and Einsteinian relativistic N-body gravity simulator built with a shared pure-Rust physics core (`f64`), dual Web/Native rendering (`Three.js WebGPU/TSL` + `wgpu`), and zero-WebView native desktop and mobile apps.

Live Web/PWA: <https://gravitation-8f550.web.app>  
Downloads Portal: <https://gravitation-8f550.web.app/downloads>

---

## Tech Stack

| Layer                  | Technology                                                                                                                              |
| :--------------------- | :-------------------------------------------------------------------------------------------------------------------------------------- |
| **Web Frontend / PWA** | Angular `22.3.4` (zoneless, OnPush, Signals, `resource()`), `@angular/build` `22.3.2`                                                   |
| **Web 3D Rendering**   | Three.js `0.187.0` (`three/webgpu` + TSL shaders, lazy-loaded off the initial route)                                                    |
| **Physics & WASM**     | Rust (`edition = 2021`), `gravitation-core`, `gravitation-sim`, `wasm-bindgen 0.2` (`+simd128`)                                         |
| **Native Apps**        | `wgpu 30`, `egui 0.38.1`, `winit 0.30.13` (Windows x86_64, Linux Crostini, Android/Fire HD)                                             |
| **Testing & Tooling**  | TypeScript `~6.0.3`, Vitest `^5.1.2`, Playwright `^1.66.1`, `@axe-core/playwright`, ESLint `^10.17.0`, Prettier `^3.10.3`, Node CI `24` |

---

## Repository Layout

- `crates/` — Pure-Rust workspace crates (`gravitation-core`, `gravitation-sim`, `gravitation-render-wgpu`, `gravitation-audio`, `gravitation-hud`, `gravitation-wasm`)
- `apps/web/` — Angular 22 PWA (`SimulatorPageComponent` at `/`, `DownloadsPageComponent` at `/downloads`)
- `apps/desktop-native/` — Zero-WebView native Windows/Linux desktop binary (`wgpu` + `egui`)
- `apps/android-native/` — Zero-WebView native Android / Fire HD 10 `NativeActivity` APK (`arm64-v8a`, `armeabi-v7a`, `x86_64`)
- `packages/engine/` — Framework-agnostic TypeScript orchestration engine (`@gravitation/engine`, pure `@gravitation/engine/core` subpath)
- `e2e/` — Headless Playwright E2E and WCAG 2.2 AA accessibility smoke tests
- `assets/textures/` — `11` embedded planetary JPEGs (`12` GPU texture array layers)
- `vendor/bug-smasher/` — Vendored Bug Smasher web/shared SDK packages

---

## Quick Start

### 1. Prerequisites

- Node.js `24+` and npm
- Rust stable toolchain with `wasm32-unknown-unknown`, `clippy`, and `rustfmt`
- `wasm-pack` (`cargo install wasm-pack` or `taiki-e/install-action`)
- [`mkcert`](https://github.com/FiloSottile/mkcert) for local HTTPS development certificates

### 2. Install & Configure Local Environment

```bash
make install          # npm ci
make install-hooks    # configures git core.hooksPath=.githooks (port collision guard)
make setup-ssl        # generates .certs/localhost.pem & key via mkcert
make check-ports      # validates ports.json (frontend 4304, AI port 4604)
```

### 3. Build WASM & Run Dev Server

```bash
make wasm-build       # builds crates/gravitation-wasm/pkg with +simd128
make dev-web          # serves https://127.0.0.1:4304 (AI/agent mode: AGENT=1 -> 4604)
```

Local ports are governed by [`ports.json`](ports.json) and checked automatically by `.githooks/pre-commit`:

| Role     | Standard Port | AI Port (`AGENT=1` / `AI_PORT_MODE=1`) | Protocol | Host        |
| :------- | :-----------: | :------------------------------------: | :------: | :---------- |
| Frontend |    `4304`     |                 `4604`                 | `https`  | `127.0.0.1` |

`AI_PORT_MODE` and `AGENT` are parsed strictly (`'1'` or `'true'` activates `4604`; `'0'` and `'false'` remain on `4304`).

---

## Verification & Testing

```bash
make check-ports      # node scripts/verify-ports.mjs
make format-check     # cargo fmt --check + prettier --check
make lint             # cargo clippy -D warnings + eslint
make typecheck        # cargo check (native + wasm32) + tsc
make test             # cargo test --workspace --release + vitest run
npm run build:web     # production Angular 22 PWA build
npm run test:e2e      # headless Playwright E2E + axe WCAG 2.2 AA (AGENT=1 on port 4604)
```

---

## Documentation

- [Build & Deployment Guide](docs/BUILD_AND_DEPLOY.md) — Firebase Hosting targets, native Windows/Linux/Android builds, Bug Smasher config/sync, and CI artifacts
- [Verification Report](docs/VERIFICATION_REPORT.md) — Live test, bundle, WASM, accessibility, and multi-tier verification metrics
- [Texture Credits](docs/TEXTURE_CREDITS.md) — Licensing for all `11` NASA/CC BY 4.0 planetary textures
- [Persona Audit Report](docs/reports/PERSONA_AUDIT.md) — Cross-persona audit scorecard and prioritized remediation backlog
- [ADR 0001: Dual Web & Native Architecture](docs/adr/0001-dual-web-native-architecture.md) — Pure-Rust core + zero-WebView native decision record
- [ADR 0002: Floating-Origin Precision](docs/adr/0002-floating-origin-precision.md) — `f64` simulation to `f32` GPU subtraction boundary
