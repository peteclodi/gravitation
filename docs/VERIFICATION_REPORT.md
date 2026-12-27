# Gravitation — End-to-End Verification Report

Last Updated: `2026-12-27` · Web/PWA: **`https://gravitation-8f550.web.app`**

---

## 1. Architecture Summary

Gravitation ships a shared pure-Rust physics workspace (`gravitation-core`, `gravitation-sim`) with **zero** Tauri or Capacitor dependencies:

- **Web / Offline PWA (`apps/web`)**: Angular `22.3.4` (zoneless, OnPush, Signals, `resource()`), Three.js `0.187.0` (`three/webgpu` + TSL), and Rust WASM SIMD (`crates/gravitation-wasm`).
- **Windows & Linux Desktop (`apps/desktop-native`)**: Zero-WebView native binary built on `wgpu 30`, `egui 0.38.1`, and `winit 0.30.13`. Direct `msiexec.exe` execution handles Windows MSI updates without spawning `cmd.exe`.
- **Android / Fire HD 10 (`apps/android-native`)**: Zero-WebView `android.app.NativeActivity` shell packaging `arm64-v8a`, `armeabi-v7a`, and `x86_64` Rust shared libraries.

---

## 2. Automated Verification Metrics

| Check                           | Result                                                                                                                                                            |
| :------------------------------ | :---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Rust Unit & Integration**     | `86` `#[test]` functions across crates and native apps (`cargo test -p gravitation-desktop`: `24/24` unit + `2/2` integration passing, `1` live-API test ignored) |
| **TypeScript / Vitest**         | `26/26` test files, `87/87` tests passing (`npm run test`)                                                                                                        |
| **WASM SIMD Artifact**          | `apps/web/dist/gravitation/browser/wasm/gravitation_wasm_bg.wasm`: `274 KB` (`+simd128`)                                                                          |
| **Port Governance**             | `node scripts/verify-ports.mjs`: **PASS** (frontend `4304` / AI `4604`, `https://127.0.0.1`)                                                                      |
| **Static Analysis & Typecheck** | ESLint (`packages`, `apps/web/src`) + `tsc --noEmit` (root & `apps/web`) — **PASS (0 errors)**                                                                    |
| **Web Production Build**        | `ng build --configuration production` — **PASS (0 budget warnings)**                                                                                              |

---

## 3. Web Bundle Footprint (Lazy `three/webgpu`)

Importing pure domain enums, types, and catalog helpers from `@gravitation/engine/core` and lazily importing `GravitationEngine` (`three/webgpu`) inside `GravitationStore.mount()` keeps `/downloads` free of 3D engine parse overhead:

| Chunk                                |    Raw Size | Transfer Size | Role                                    |
| :----------------------------------- | ----------: | ------------: | :-------------------------------------- |
| `main-*.js` + `styles-*.css`         | `256.94 kB` |    `70.13 kB` | Initial shell (budget warning: `1.6MB`) |
| `downloads-page-component` (lazy)    |  `27.66 kB` |     `7.74 kB` | Downloads portal (no `three/webgpu`)    |
| `simulator-page-component` (lazy)    | `690.10 kB` |   `135.15 kB` | Simulator route & UI panels             |
| `index` (lazy `@gravitation/engine`) | `952.36 kB` |   `211.65 kB` | `GravitationEngine` + `three/webgpu`    |

---

## 4. Physics & Cross-Tier Simulation Benchmarks

- **Kepler 2-body (10,000 orbits, `e = 0.5`)**: `|ΔE/E₀| = 1.489e-14`, `|ΔL/L₀| = 4.881e-15`, `|ΔP| = 4.699e-22`
- **Mercury 1PN Perihelion Precession**: `42.9805"/cy` (`rel_err = 4.864e-7`)
- **Binary Pulsar 2.5PN Peters–Mathews Inspiral**: `e = 0` (`rel_err = 6.466e-5`), `e = 0.3` (`rel_err = 5.204e-3`)
- **Schwarzschild Gravitational Time Dilation**: integrated error `9.515e-14`
- **Cross-Tier Soak (`tier-soak.spec.ts`)**:
  - **Balanced (Fire HD 10, Mali-G52 MC2, WebGL2)**: `maxParticles = 2,000`, `64×64` spacetime grid, `< 200 MB` VRAM budget
  - **High (GTX 650 Ti Boost 2 GB, WebGL2 ANGLE DX11)**: `maxParticles = 8,000`, `96×96` grid, `< 350 MB` VRAM budget
  - **Ultra (GTX 1060 3 GB, WebGPU DX12)**: `maxParticles = 35,000`, `160×160` grid, `< 500 MB` VRAM budget

---

## 5. Security, Accessibility & Reliability

- **Headers & CSP (`firebase.json`)**: Strict `Content-Security-Policy` (`script-src 'self' 'wasm-unsafe-eval' https://bug-smasher-ce9fb.web.app/sdk/`), `Strict-Transport-Security`, `Permissions-Policy`, `X-Frame-Options: DENY`, `COOP: same-origin`, `COEP: require-corp`, `X-Content-Type-Options: nosniff`.
- **Theming & Pre-Paint Init**: Dual `Light` / `Dark` / `System` semantic CSS tokens with CSP-safe external `/theme-init.js` (zero inline script execution).
- **WCAG 2.2 AA**: `>= 4.5:1` contrast verified across Dark and Light themes, `>= 24×24px` target sizes, keyboard navigation and camera alternatives (`Arrows`, `Shift+Arrows`, `+`/`-`, `Y`, `Escape`), and consistent Help / Keyboard Shortcuts dialog (`<dialog>`) across `/` and `/downloads`.
- **Hexagonal Domain Purity**: `ChallengeTracker` uses an injected `ChallengeStoragePort` with zero `localStorage` references under `packages/engine/src/domain/`.
- **GPU Context-Loss Recovery**: `webglcontextlost`/`webglcontextrestored` listeners and WebGPU `device.lost` observation emit recoverable UI state instead of silently freezing.
