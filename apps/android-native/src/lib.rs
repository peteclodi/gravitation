//! True native zero-WebView Android entrypoint for Amazon Fire HD 10 (`arm64-v8a`, `armeabi-v7a`)
//! and Intel Chromebooks (`x86_64` ARCVM).
//!
//! Shares 100% of physics, `wgpu` HDR rendering, `egui` cockpit/HUD, procedural audio, and
//! touch/pointer interaction with `gravitation-desktop`.

use std::path::PathBuf;

/// Native shared library name loaded by `MainActivity.java` and declared in `AndroidManifest.xml`.
pub const ANDROID_LIB_NAME: &str = "gravitation_android";

/// Minimum Android API level (API 26 covers Fire OS 7 API 28, Fire OS 8 API 30+, and `ChromeOS` ARCVM).
pub const MIN_SDK_VERSION: u32 = 26;

pub use gravitation_desktop;

/// Target ABIs packaged inside the APK (`x86_64` enables native Intel Chromebook ARCVM execution).
pub const SUPPORTED_ANDROID_ABIS: [&str; 3] = ["arm64-v8a", "armeabi-v7a", "x86_64"];

/// Resolve the JSON settings path inside Android's private internal app files directory.
pub fn resolve_android_settings_path(internal_data_dir: Option<PathBuf>) -> Option<PathBuf> {
    internal_data_dir.map(|dir| dir.join("settings.json"))
}

/// Android `NativeActivity` main loop entrypoint invoked by `android-activity`.
#[cfg(target_os = "android")]
#[allow(unsafe_code)]
#[no_mangle]
pub fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use winit::event_loop::EventLoop;
    use winit::platform::android::EventLoopBuilderExtAndroid;

    let settings_path = resolve_android_settings_path(app.internal_data_path());
    let mut builder = EventLoop::builder();
    builder.with_android_app(app);
    let Ok(event_loop) = builder.build() else {
        return;
    };
    let _ = gravitation_desktop::DesktopApp::run_with_event_loop(event_loop, settings_path);
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST_XML: &str = include_str!("../android/app/src/main/AndroidManifest.xml");
    const APP_GRADLE: &str = include_str!("../android/app/build.gradle");
    const MAIN_ACTIVITY_JAVA: &str =
        include_str!("../android/app/src/main/java/app/gravitation/mobile/MainActivity.java");
    const APK_PROVIDER_JAVA: &str =
        include_str!("../android/app/src/main/java/app/gravitation/mobile/ApkUpdateProvider.java");

    #[test]
    fn settings_path_resolves_inside_internal_data_dir() {
        assert_eq!(resolve_android_settings_path(None), None);
        let resolved = resolve_android_settings_path(Some(PathBuf::from(
            "/data/user/0/app.gravitation.mobile/files",
        )));
        assert_eq!(
            resolved,
            Some(PathBuf::from(
                "/data/user/0/app.gravitation.mobile/files/settings.json"
            ))
        );
    }

    #[test]
    fn android_shell_invariants_are_zero_webview_and_multi_abi() {
        assert!(MANIFEST_XML.contains(&format!("android:value=\"{ANDROID_LIB_NAME}\"")));
        assert!(MANIFEST_XML.contains("android:screenOrientation=\"sensorLandscape\""));
        assert!(MANIFEST_XML.contains("android.hardware.vulkan.version"));
        assert!(MANIFEST_XML.contains("android:glEsVersion=\"0x00030002\""));
        assert!(MAIN_ACTIVITY_JAVA.contains(&format!("System.loadLibrary(\"{ANDROID_LIB_NAME}\")")));
        assert!(MAIN_ACTIVITY_JAVA.contains("FLAG_KEEP_SCREEN_ON"));
        assert!(APP_GRADLE.contains(&format!("minSdk {MIN_SDK_VERSION}")));
        for abi in SUPPORTED_ANDROID_ABIS {
            assert!(APP_GRADLE.contains(abi), "missing ABI filter: {abi}");
        }
        assert!(MANIFEST_XML.contains("android.permission.INTERNET"));
        assert!(MANIFEST_XML.contains("android.permission.REQUEST_INSTALL_PACKAGES"));
        assert!(MANIFEST_XML.contains("app.gravitation.mobile.ApkUpdateProvider"));
        assert!(APK_PROVIDER_JAVA.contains("gravitation-update.apk"));
        // Guarantee zero Capacitor / Cordova / WebView / AndroidX wrapper dependencies.
        for haystack in [
            MANIFEST_XML,
            APP_GRADLE,
            MAIN_ACTIVITY_JAVA,
            APK_PROVIDER_JAVA,
        ] {
            let lower = haystack.to_ascii_lowercase();
            assert!(
                !lower.contains("capacitor"),
                "unexpected capacitor reference"
            );
            assert!(!lower.contains("cordova"), "unexpected cordova reference");
            assert!(!lower.contains("webkit"), "unexpected webkit reference");
            assert!(!lower.contains("androidx"), "unexpected androidx reference");
        }
    }
}
