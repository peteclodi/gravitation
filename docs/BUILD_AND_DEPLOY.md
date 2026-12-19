# Gravitation — Build & Deployment Guide

This guide covers all three deployment targets:
1. **Web / Offline PWA** on Firebase Hosting (`https://gravitation-8f550.web.app`)
2. **Windows Laptops & Desktops** via Tauri 2 (`.exe` NSIS & `.msi` installers)
3. **Amazon Fire HD 10** via Capacitor Android (`.apk` tuned for Fire OS 7/8 & ARM Mali)

---

## Prerequisites

- **Node.js** `>= 24.15.0` (e.g. `nvm use default`)
- **Rust** stable with `wasm32-unknown-unknown` target + `wasm-pack`
- **Windows desktop builds** (on Windows): Visual Studio C++ Build Tools + WebView2 Runtime (embedded bootstrapper enabled in `tauri.conf.json`)
- **Fire HD 10 APK builds**: JDK 21 (required by Android Gradle Plugin 9.4.1) + Android SDK (`ANDROID_HOME`) + `adb` for sideloading

---

## 1. Web / Offline PWA (Firebase Hosting)

Live URL: `https://gravitation-8f550.web.app` (project `gravitation-8f550`, Spark free plan).

```bash
npm run wasm:build
npm run build:web
firebase deploy --only hosting --project gravitation-8f550 --non-interactive
```

Key headers configured in [`firebase.json`](../firebase.json):
- `Cross-Origin-Opener-Policy: same-origin`
- `Cross-Origin-Embedder-Policy: require-corp`
- `Content-Type: application/wasm` + immutable caching on `.wasm`
- `Cache-Control: no-cache` on `index.html`, `ngsw-worker.js`, `ngsw.json`, and `manifest.webmanifest`

---

## 2. Windows Desktop App (Tauri 2)

Location: [`apps/desktop`](../apps/desktop)

The Tauri 2 Rust crate at `apps/desktop/src-tauri/Cargo.toml` defines a standalone `[workspace]` table so root Cargo checks (`wasm32-unknown-unknown`, `clippy --workspace`) remain fast and free of Linux WebKit dependencies.

Native commands exposed to the renderer (powered directly by `gravitation-core`):
- `get_native_runtime_info` — host OS, architecture, CPU thread count, crate version
- `run_native_physics_self_check` — steps `OurSolarSystem` for 10 days natively and returns energy drift

Build on Windows:
```powershell
npm ci
npm run build:desktop
```
Outputs:
- `apps/desktop/src-tauri/target/release/bundle/nsis/Gravitation_0.1.0_x64-setup.exe`
- `apps/desktop/src-tauri/target/release/bundle/msi/Gravitation_0.1.0_x64_en-US.msi`

Development server:
```powershell
npm run dev --workspace=@gravitation/desktop
```

---

## 3. Amazon Fire HD 10 Tablet (Capacitor Android APK)

Location: [`apps/mobile`](../apps/mobile)

Fire HD 10 optimizations applied in `apps/mobile/android/`:
- `minSdkVersion <= 28` for Fire OS 7 (API 28) & Fire OS 8 (API 30+)
- `android:hardwareAccelerated="true"`, `android:largeHeap="true"`, `android:allowBackup="false"`
- `android:screenOrientation="sensorLandscape"`
- Edge-to-edge immersive fullscreen with transient swipe bars (`WindowCompat` / `WindowInsetsControllerCompat`)

Build & sync web assets into the Android shell:
```bash
npm run wasm:build
npm run build:web
npm run sync:mobile
```

Build the APK (requires JDK 21 + Android SDK):
```bash
cd apps/mobile/android
./gradlew assembleDebug
```

Sideload onto a Fire HD 10 with USB Debugging enabled:
```bash
adb install -r apps/mobile/android/app/build/outputs/apk/debug/app-debug.apk
```

---

## 4. Automated CI Artifacts (GitHub Actions)

The workflow at [`.github/workflows/build-native.yml`](../.github/workflows/build-native.yml) runs on pushes/PRs to `main` (and manual `workflow_dispatch`):
- `verify`: Rust + WASM SIMD + format + lint + typecheck + release physics benchmarks + Vitest + Angular 22 production build
- `build-windows-tauri` (`windows-latest`): uploads `.exe` and `.msi` installers as `gravitation-windows-installers`
- `build-fire-hd10-apk` (`ubuntu-latest`): uploads `app-debug.apk` as `gravitation-fire-hd10-apk`
