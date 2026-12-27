# ADR 0001: Dual Web & Zero-WebView Native Architecture

- **Status:** Accepted
- **Date:** 2026-12-27

## Context

Gravitation targets two distinct runtime classes:

1. **Instant-access Web / Offline PWA** (`apps/web`): Chromebooks, iPads, and desktop browsers running Angular `22.3.4` (zoneless, OnPush, Signals) and Three.js `0.187.0` (`three/webgpu` + TSL).
2. **High-throughput Native Desktop & Mobile** (`apps/desktop-native`, `apps/android-native`): Windows x86_64, Linux/ChromeOS Crostini, Amazon Fire HD 10, and Android/ARCVM Chromebooks.

Earlier prototypes evaluated WebView-hosted wrappers (Tauri 2 and Capacitor), which duplicated browser memory overhead, introduced WebGPU/WebGL2 driver gaps on embedded GPUs (Mali-G52, VirtIO), and risked physics divergence if simulation logic lived in TypeScript.

## Decision

Share one pure-Rust physics core across all platforms and render natively on desktop/mobile without any WebView shell:

- **Pure-Rust Simulation Core (`crates/gravitation-core`, `crates/gravitation-sim`)**: Zero-dependency `f64` Newtonian + Post-Newtonian integrator (`unsafe_code = "forbid"`), shared identically by native and WebAssembly targets.
- **WebAssembly SIMD Bridge (`crates/gravitation-wasm`)**: Exposes pre-allocated flat linear-memory buffers (`+simd128`) consumed via `SimulationPort` (`packages/engine/src/domain/ports.ts`) and `WasmSimulationAdapter` (`packages/engine/src/adapters/wasm-simulation-adapter.ts`).
- **Zero-WebView Native Apps**: `apps/desktop-native` (Windows/Linux) and `apps/android-native` (`android.app.NativeActivity` across `arm64-v8a`, `armeabi-v7a`, `x86_64`) render directly via `crates/gravitation-render-wgpu` (`wgpu 30`), `crates/gravitation-hud` (`egui 0.38.1`), and `crates/gravitation-audio`.

## Alternatives Rejected

- **Tauri 2 / WebView2 & Capacitor shells**: Rejected due to WebView memory overhead, inconsistent WebGPU availability on Fire HD 10 / Crostini, and slower startup.
- **Dual TypeScript + Rust physics implementations**: Rejected to avoid numerical drift between Web and Native orbital integrators.

## Consequences

- **Positive:** Identical orbital dynamics, single source of truth in Rust, zero WebView runtime footprint on native targets, and clean Hexagonal ports (`SimulationPort`, `RendererPort`, `ChallengeStoragePort`) in `packages/engine`.
- **Trade-off:** Native UI (`gravitation-hud`) and Web UI (`apps/web`) are maintained independently, requiring coordinated feature parity and multi-target CI verification (`.github/workflows/build-native.yml`).
