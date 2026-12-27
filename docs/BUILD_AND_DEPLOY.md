# Gravitation — Build & Deployment Guide

Gravitation ships **true, independent, zero-WebView native apps** built directly on top of the shared pure-Rust `gravitation-core` / `gravitation-sim` physics engine and `wgpu 30` + `egui 0.38.1`, alongside the live Web/PWA for Chromebooks, iPads, and instant browser access.

| Target                            | Technology                                                                      | Hardware Calibration                                                                                  |
| :-------------------------------- | :------------------------------------------------------------------------------ | :---------------------------------------------------------------------------------------------------- |
| **Web / Offline PWA**             | Angular `22.3.4` (zoneless) + Three.js `0.187.0` + Rust WASM SIMD (`+simd128`)  | Chromebooks, iPads, Desktop Browsers ([gravitation-8f550.web.app](https://gravitation-8f550.web.app)) |
| **Windows Native**                | Pure Rust `wgpu 30` (DX12 / Vulkan / GL 4.6) + `egui 0.38.1` + `winit 0.30.13`  | GTX 1060 3 GB (Ultra), GTX 650 Ti Boost 2 GB (High) — **zero WebView2**                               |
| **Fire HD 10 & Chromebook ARCVM** | Pure Rust `NativeActivity` + `cargo-ndk` (`arm64-v8a`, `armeabi-v7a`, `x86_64`) | ARM Mali-G52 (Vulkan 1.1 / GLES 3.2) & Intel Chromebook ARCVM — **zero WebView**                      |
| **Linux / Chromebook Crostini**   | Pure Rust `wgpu 30` + `egui 0.38.1` + ALSA (`gravitation_<version>_amd64.deb`)  | Intel Chromebook Linux Dev Environment (VirtIO GPU)                                                   |

---

## 1. Local Setup, Ports & Hooks

Local development ports are governed by [`ports.json`](../ports.json) and enforced by `scripts/verify-ports.mjs` and `.githooks/pre-commit`:

- **Frontend port**: `4304` (standard) / `4604` (AI/agent mode when `AI_PORT_MODE` or `AGENT` is `'1'` or `'true'`; `'0'`/`'false'` stay on `4304`)
- **Protocol & Host**: `https://127.0.0.1`

```bash
make install          # install npm workspace dependencies (npm ci)
make install-hooks    # set core.hooksPath=.githooks and chmod +x pre-commit
make setup-ssl        # generate local HTTPS certificates via mkcert into .certs/
make check-ports      # validate ports.json has zero collisions or range violations
```

---

## 2. Bug Smasher Configuration & SDK Sync

Vendored Bug Smasher SDKs live under `vendor/bug-smasher/` (see [`vendor/bug-smasher/README.md`](../vendor/bug-smasher/README.md)). Runtime config (`apps/web/public/bug-smasher-config.json`) is gitignored and generated from environment variables or `.env.local`:

```bash
make config-bug-smasher   # runs scripts/write-bug-smasher-config.mjs
make sync-bug-smasher     # syncs vendored packages from BUG_SMASHER_REPO_DIR
```

Only same-origin `/` and `https://bug-smasher-ce9fb.web.app/sdk/` are permitted for `sdkBundleUrl`.

---

## 3. Web / Offline PWA (Firebase Hosting)

Live URL: `https://gravitation-8f550.web.app` (project `gravitation-8f550`, Spark free plan). Hosting uses two explicit targets: `hosting:web` and `hosting:downloads`.

```bash
npm run config:bug-smasher
npm run wasm:build
npm run build:web
firebase deploy --only hosting:web --project gravitation-8f550 --non-interactive
```

To deploy the downloads manifest redirect target independently:

```bash
npm run deploy:downloads   # firebase deploy --only hosting:downloads --project gravitation-8f550 --non-interactive
```

Or run the bundled helper: `npm run deploy` (runs `config:bug-smasher`, `wasm:build`, `build:web`, and deploys `hosting:web`).

---

## 4. True Native Windows Desktop (`apps/desktop-native`)

- Standalone LTO binary with all **11 embedded planetary JPEGs** (**12 `texture_2d_array` layers** including fallback white layer — see `crates/gravitation-render-wgpu/src/textures.rs`).
- Automatically selects **DX12 / Vulkan / Metal** (with automatic **OpenGL** fallback) and calibrates hardware tiers (`GTX 1060 3 GB` → Ultra `4× MSAA`, `GTX 650 Ti Boost 2 GB` → High `2× MSAA`).
- Windows MSI self-updates execute `msiexec.exe` directly without invoking `cmd.exe` or generating batch scripts.
- Persists user and `< 30 FPS` auto-tuned settings to `%APPDATA%\Gravitation\settings.json`.

Build locally on Windows:

```powershell
cargo build -p gravitation-desktop --release
```

Output: `target\release\gravitation.exe` (WiX installer manifest lives at `apps/desktop-native/wix/main.wxs`).

---

## 5. True Native Fire HD 10 & Intel Chromebook ARCVM (`apps/android-native`)

- Pure Rust `libgravitation_android.so` hosted inside a minimal `android.app.NativeActivity` shell (`minSdk 26`, `sensorLandscape`, sticky immersive fullscreen, `FLAG_KEEP_SCREEN_ON`, zero WebView).
- Builds **three native ABIs** with zero ARM emulation on Intel Chromebooks: `arm64-v8a`, `armeabi-v7a`, and `x86_64`.
- Automatically prefers **Vulkan 1.1** with seamless **OpenGL ES 3.2** fallback.
- Updater enforces HTTPS redirect allowlisting (`github.com` / `objects.githubusercontent.com`) and bounded manifest reads.

Build locally (requires JDK 21, Android SDK/NDK, and `cargo-ndk`):

```bash
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo install cargo-ndk
cargo ndk -P 26 -t arm64-v8a -t armeabi-v7a -t x86_64 \
  -o apps/android-native/android/app/src/main/jniLibs \
  build --release -p gravitation-android
cd apps/android-native/android && ./gradlew assembleDebug
```

Sideload onto Fire HD 10 or Chromebook (with ADB debugging enabled):

```bash
adb install -r apps/android-native/android/app/build/outputs/apk/debug/app-debug.apk
```

---

## 6. True Native Intel Chromebook Crostini / Linux (`apps/desktop-native`)

CI stamps both `DEBIAN/control` `Version:` and the `.deb` filename with `2.0.${GITHUB_RUN_NUMBER}` (`gravitation_2.0.<run>_amd64.deb`). Download the latest `.deb` from `https://gravitation-8f550.web.app/downloads`, right-click it in ChromeOS **Files**, and select **Install with Linux** (or run `sudo apt install ./gravitation_2.0.<run>_amd64.deb`).

Build locally on Linux:

```bash
sudo apt-get install -y libasound2-dev
cargo build -p gravitation-desktop --release --features linux-audio
```

---

## 7. Automated CI Artifacts (GitHub Actions)

Every push and PR to `main` runs [`.github/workflows/build-native.yml`](../.github/workflows/build-native.yml). Push runs on `main` publish rolling native installers to `peteclodi/gravitation-releases` and deploy `hosting:downloads` + `hosting:web` followed by HTTP/security-header/cache-policy smoke checks:

| Artifact Name                           | Contents                                                                                                                                |
| :-------------------------------------- | :-------------------------------------------------------------------------------------------------------------------------------------- |
| `gravitation-windows-native`            | `gravitation.exe`, `gravitation.pdb`, `Gravitation-Windows-x86_64-portable.zip`, `Gravitation-Windows-x86_64.msi` (when WiX is present) |
| `gravitation-linux-chromebook-crostini` | `gravitation` binary, `gravitation_2.0.<run>_amd64.deb`                                                                                 |
| `gravitation-fire-hd10-chromebook-apk`  | `gravitation-fire-hd10-chromebook-native.apk` (`arm64-v8a`, `armeabi-v7a`, `x86_64`)                                                    |

---

## 8. Workspace Verification Commands

```bash
make check-ports    # node scripts/verify-ports.mjs
make format-check   # cargo fmt --all -- --check + prettier --check
make lint           # cargo clippy --workspace --all-targets -- -D warnings + eslint
make typecheck      # cargo check (native + wasm32) + tsc --noEmit
make test           # cargo test --workspace --release + vitest run
npm run build:web   # production Angular 22 PWA build
npm run test:e2e    # headless Playwright E2E + axe WCAG 2.2 AA (AGENT=1 on port 4604)
```
