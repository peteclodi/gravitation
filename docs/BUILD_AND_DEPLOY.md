# Gravitation — Build & Deployment Guide

Gravitation ships **true, independent, zero-WebView native apps** built directly on top of the shared pure-Rust `gravitation-core` / `gravitation-sim` physics engine and `wgpu 30` + `egui 0.38.1`, alongside the live Web/PWA for Chromebooks, iPads, and instant browser access.

| Target | Technology | Hardware Calibration |
| :--- | :--- | :--- |
| **Web / Offline PWA** | Angular 22 (zoneless) + Three.js + Rust WASM SIMD | Chromebooks, iPads, Desktop Browsers ([gravitation-8f550.web.app](https://gravitation-8f550.web.app)) |
| **Windows Native** | Pure Rust `wgpu` (DX12 / Vulkan / GL 4.6) + `egui` + `winit` | GTX 1060 3 GB (Ultra), GTX 650 Ti Boost 2 GB (High) — **zero WebView2** |
| **Fire HD 10 & Chromebook ARCVM** | Pure Rust `NativeActivity` + `cargo-ndk` (`arm64-v8a`, `armeabi-v7a`, `x86_64`) | ARM Mali-G52 (Vulkan 1.1 / GLES 3.2) & Intel Chromebook ARCVM — **zero WebView** |
| **Linux / Chromebook Crostini** | Pure Rust `wgpu` + `egui` + ALSA (`gravitation_2.0.0_amd64.deb`) | Intel Chromebook Linux Dev Environment (VirtIO GPU) |

---

## 1. Web / Offline PWA (Firebase Hosting)

Live URL: `https://gravitation-8f550.web.app` (project `gravitation-8f550`, Spark free plan).

```bash
npm run wasm:build
npm run build:web
firebase deploy --only hosting --project gravitation-8f550 --non-interactive
```

---

## 2. True Native Windows Desktop (`apps/desktop-native`)

- Standalone LTO binary (**~19 MB**) with all 7 NASA 2K planetary textures embedded directly inside the executable.
- Automatically selects **DX12 / Vulkan / Metal** (with automatic **OpenGL** fallback) and calibrates hardware tiers (`GTX 1060 3 GB` → Ultra `4× MSAA`, `GTX 650 Ti Boost 2 GB` → High `2× MSAA`).
- Persists user and `< 30 FPS` auto-tuned settings to `%APPDATA%\Gravitation\settings.json`.
- Zero WebView2, zero Node.js runtime, mouse + keyboard + touch supported.

Build locally on Windows:
```powershell
cargo build -p gravitation-desktop --release
```
Output: `target\release\gravitation.exe` (WiX installer manifest lives at `apps/desktop-native/wix/main.wxs`).

---

## 3. True Native Fire HD 10 & Intel Chromebook ARCVM (`apps/android-native`)

- Pure Rust `libgravitation_android.so` hosted inside a minimal `android.app.NativeActivity` shell (`minSdk 26`, `sensorLandscape`, sticky immersive fullscreen, `FLAG_KEEP_SCREEN_ON`, empty Gradle `dependencies {}`).
- Builds **three native ABIs** with zero ARM emulation on Intel Chromebooks: `arm64-v8a`, `armeabi-v7a`, and `x86_64`.
- Automatically prefers **Vulkan 1.1** with seamless **OpenGL ES 3.2** fallback.
- Persists settings to Android's internal app files directory (`settings.json`).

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

## 4. True Native Intel Chromebook Crostini / Linux (`apps/desktop-native`)

Download `gravitation_2.0.0_amd64.deb` from GitHub Actions, right-click it in ChromeOS **Files**, and select **Install with Linux** (or run `sudo apt install ./gravitation_2.0.0_amd64.deb`).

Build locally on Linux:
```bash
sudo apt-get install -y libasound2-dev
cargo build -p gravitation-desktop --release --features linux-audio
```

---

## 5. Automated CI Artifacts (GitHub Actions)

Every push to `main` runs [`.github/workflows/build-native.yml`](../.github/workflows/build-native.yml) and publishes ready-to-download artifacts at `https://github.com/peteclodi/gravitation/actions`:

| Artifact Name | Contents |
| :--- | :--- |
| `gravitation-windows-native` | `gravitation.exe`, `Gravitation-Windows-x86_64-portable.zip`, `Gravitation-Windows-x86_64.msi` (when WiX is present) |
| `gravitation-linux-chromebook-crostini` | `gravitation` binary, `gravitation_2.0.0_amd64.deb` |
| `gravitation-fire-hd10-chromebook-apk` | `gravitation-fire-hd10-chromebook-native.apk` (`arm64-v8a`, `armeabi-v7a`, `x86_64`) |

---

## 6. Workspace Verification Commands

```bash
make format-check   # cargo fmt + prettier
make lint           # cargo clippy -D warnings + eslint
make typecheck      # cargo check (native + wasm32) + tsc
make test           # cargo test --workspace --release + vitest
```
