# Gravitation — End-to-End Verification Report

All six delivery phases have been implemented, verified, and deployed for web/PWA testing at **`https://gravitation-8f550.web.app`**.

---

## 1. Phase 1 — Rust `f64` Physics Benchmarks (`gravitation-core`)
Verified via `cargo test --workspace --release` (**14/14 passing** across `gravitation-core` + `gravitation-wasm`):
- **Kepler 2-body (10,000 orbits, `e = 0.5`)**: `|ΔE/E₀| = 1.489e-14`, `|ΔL/L₀| = 4.881e-15`, `|ΔP| = 4.699e-22`
- **Chaotic 6-body & Inelastic Merger**: `|ΔP| = 6.752e-18`, Merger `|ΔP| = 0.000`, `|ΔM| = 0.000`
- **Mercury 1PN Perihelion Precession**: `42.9805"/cy` vs exact `42.9805"/cy` (`rel_err = 4.864e-7`)
- **Binary Pulsar 2.5PN Peters–Mathews Inspiral**: `e = 0` (`rel_err = 6.466e-5`), `e = 0.3` (`rel_err = 5.204e-3`)
- **Schwarzschild Gravitational Time Dilation**: static/circular exact match, integrated `err = 9.515e-14`
- **Hierarchical Sun–Earth–Moon Auto-Orbit**: isolated `e < 1e-12`; 3-body `r/r₀ ∈ [0.9782, 1.0180]`
- **Roche Limit, Radiative Climate (`~288 K` at 1 AU), and All 7 Presets**: NaN-free

---

## 2. Phases 2–4 — WASM SIMD, GPU Pipeline, Spectacles & Audio
- **WASM SIMD (`crates/gravitation-wasm`)**: 5/5 unit tests passing (`gravitation_wasm_bg.wasm` ≈ 140 KB), covering floating-origin packing, auto-orbit & co-moving preview buffers, retarded-time 2.5PN quadrupole GW ripples vs. Newtonian silence, Roche tidal streams, and merger ejecta cooling.
- **TypeScript Unit Tests (`vitest run`)**: 32/32 tests passing across 10 files:
  - `catalog.spec.ts` (including tight-zoom Exhibit framing)
  - `gpu-profiler.spec.ts` (Tier 1 Fire HD 10, Tier 2 GTX 650 Ti Boost 2 GB, Tier 3 GTX 1060 3 GB, iPad M-series, SwiftShader rejection, manual overrides)
  - `frame-governor.spec.ts` (DPR lock & step-down)
  - `wasm-simulation-adapter.spec.ts` (live `.wasm` binary integration + GW ripple buffer)
  - `gpu-particle-compute.spec.ts` (deterministic ring, tidal stream, and merger ejecta chunk generators)
  - `spectacle-effects.spec.ts` (pool slot advancement & expiry)
  - `cosmic-audio.spec.ts` (bounded impact params, `<= 0.035` GW hum cap, muted-by-default safety)
  - `telemetry-format.spec.ts` (unit conversions, climate classification, scientific formatting)
  - `tier-soak.spec.ts` (Phase 6 cross-tier soak suite)
  - `camera-controller.spec.ts` (Phase 6 mouse & multi-touch gesture suite)

---

## 3. Phase 5 — Native Packaging Verification
- **Firebase Hosting (`gravitation-8f550`)**: Live at `https://gravitation-8f550.web.app` with HTTP/2 `200`, `COOP: same-origin`, `COEP: require-corp`, `X-Content-Type-Options: nosniff`, and `application/wasm` immutable caching on `/wasm/gravitation_wasm_bg.wasm`.
- **Windows Desktop (`apps/desktop`)**: Valid Tauri 2 config (`tauri.conf.json`, `capabilities/default.json`), standalone Rust crate (`gravitation-core` IPC commands), and all 4 generated binary icons (`32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.ico`).
- **Amazon Fire HD 10 (`apps/mobile`)**: Capacitor 9 Android project synced (`index.html` + `gravitation_wasm_bg.wasm`), `minSdkVersion = 26` (Fire OS 7/8 compatible), `hardwareAccelerated`, `largeHeap`, `sensorLandscape`, and edge-to-edge immersive fullscreen.
- **CI Workflow**: `.github/workflows/build-native.yml` builds and uploads Windows `.exe`/`.msi` and Fire HD 10 `.apk` artifacts.

---

## 4. Phase 6 — Cross-Tier Soak, Gesture Tests & Live E2E Check
- **Tier 1 — Balanced (Amazon Fire HD 10, `Mali-G52 MC2`, WebGL2)**: PASS (`maxParticles = 2,000`, `64×64` spacetime grid, `< 200 MB` VRAM budget, `|ΔE/E₀| < 1e-9`, mean frame `< 12 ms`).
- **Tier 2 — High (GTX 650 Ti Boost 2 GB, WebGL2 ANGLE DX11)**: PASS (`maxParticles = 8,000`, `96×96` grid, `< 350 MB` VRAM budget, active finite GW ripples, mean frame `< 14 ms`, DPR governor step-down verified).
- **Tier 3 — Ultra (GTX 1060 3 GB, WebGPU DX12)**: PASS (`maxParticles = 35,000`, `160×160` grid, `< 500 MB` VRAM budget, mean WASM frame `< 18 ms`, 35k GPU particle storage chunks finite).
- **Mouse & Multi-Touch Gestures (`camera-controller.spec.ts`)**: PASS (wheel zoom clamping, right-drag orbit, Shift+right-drag pan clearing `followedBodyId`, hover/left-drag placement, 1→2 finger touch pinch/pan/tilt transition, clean listener disposal).
- **Live Browser E2E Verification (`https://gravitation-8f550.web.app`)**: PASS (**0 console errors, 0 uncaught page errors, 0 HTTP 4xx/5xx**). Verified GPU badge (`WebGL2 · High`), Relativity Lab + `0.10× c` preset + Time Dilation Monitor, `Binary Pulsar Inspiral`, `Roche Tidal Shredding`, Audio toggle, and Pause/Play.
- **Issues Found & Fixed During Live E2E**:
  1. `computeDisplayRadiusAu` clamped `scaleWithZoom` to `0.04`, making bodies oversized at tight zoom (`0.006 AU`) in `Binary Pulsar Inspiral` and `Roche Tidal Shredding`. Lowered zoom floor to `1e-5` and capped `minVisual` to `cameraDistanceAu * 0.14` in `packages/engine/src/domain/catalog.ts`.
  2. Raised `AmbientLight` in `gravitation-renderer.ts` so starless scenarios (`Roche Tidal Shredding`) clearly illuminate Jupiter and the Moon.
  3. Shifted `.lab` and `.event-toast` to `top: 110px` below `1460px` viewport width so they never overlap a wrapped two-row TopBar at `1280×800`.

---

## 5. Final Static & Security Gates
- `cargo fmt --all -- --check` & Prettier: **PASS**
- `cargo clippy --workspace --all-targets -- -D warnings` & ESLint: **PASS (0 warnings, 0 errors)**
- `cargo check` (native + `wasm32-unknown-unknown`) & strict TypeScript (`tsc --noEmit` root + `apps/web`): **PASS**
- `cargo test --workspace --release` (**14/14**) & `vitest run` (**32/32**): **PASS**
- Production Angular 22 PWA build (`ng build --configuration production`) & `capacitor sync android`: **PASS** (zero `zone.js` references)
- Security hygiene grep (`innerHTML`, `outerHTML`, `bypassSecurityTrustHtml`, `eval(`, `alert(`, `new Function`, secrets): **0 matches**
