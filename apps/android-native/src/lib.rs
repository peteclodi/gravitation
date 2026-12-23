//! True native zero-WebView Android entrypoint for Amazon Fire HD 10 (`arm64-v8a`, `armeabi-v7a`)
//! and Intel Chromebooks (`x86_64` ARCVM).
//!
//! Shares 100% of physics, `wgpu` HDR rendering, `egui` cockpit/HUD, procedural audio, and
//! touch/pointer interaction with `gravitation-desktop`.

use std::path::PathBuf;

pub mod bug_smasher_android;

/// Native shared library name loaded by `MainActivity.java` and declared in `AndroidManifest.xml`.
pub const ANDROID_LIB_NAME: &str = "gravitation_android";

/// Minimum Android API level (API 26 covers Fire OS 7 API 28, Fire OS 8 API 30+, and `ChromeOS` ARCVM).
pub const MIN_SDK_VERSION: u32 = 26;

pub use bug_smasher_android::{
    android_abi_for_arch, android_bug_smasher_config, android_bug_smasher_from_env,
    android_bug_smasher_from_env_values, android_gpu_backend_tag, resolve_android_dump_dir,
    resolve_android_log_path, AndroidBugSmasherConfig,
};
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
    use gravitation_desktop::{diag, DesktopApp, LaunchConfig};
    use winit::event_loop::EventLoop;
    use winit::platform::android::EventLoopBuilderExtAndroid;

    let internal_dir = app.internal_data_path();
    let settings_path = resolve_android_settings_path(internal_dir.clone());
    let log_path = resolve_android_log_path(internal_dir.clone());
    let dump_dir = resolve_android_dump_dir(internal_dir.clone());

    let launch_config = LaunchConfig {
        log_path,
        dump_dir: dump_dir.clone(),
        ..LaunchConfig::default()
    };
    let _active_log = diag::init_logging(&launch_config);
    if let Some(dir) = dump_dir {
        diag::install_crash_handlers(dir, false);
    }

    let bug_smasher = android_bug_smasher_from_env(internal_dir, None);

    let mut builder = EventLoop::builder();
    builder.with_android_app(app);
    let Ok(event_loop) = builder.build() else {
        return;
    };
    let _ = DesktopApp::run_with_event_loop_config_and_bug_smasher(
        event_loop,
        settings_path,
        launch_config,
        Some(bug_smasher),
    );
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

    #[test]
    fn log_path_and_dump_dir_resolve_inside_internal_data_dir() {
        assert_eq!(resolve_android_log_path(None), None);
        assert_eq!(resolve_android_dump_dir(None), None);

        let internal_dir = PathBuf::from("/data/user/0/app.gravitation.mobile/files");
        assert_eq!(
            resolve_android_log_path(Some(internal_dir.clone())),
            Some(PathBuf::from(
                "/data/user/0/app.gravitation.mobile/files/gravitation.log"
            ))
        );
        assert_eq!(
            resolve_android_dump_dir(Some(internal_dir)),
            Some(PathBuf::from(
                "/data/user/0/app.gravitation.mobile/files/dumps"
            ))
        );
    }

    #[test]
    fn android_bug_smasher_config_populates_android_metadata_tags_and_redacts_debug() {
        use gravitation_desktop::bug_smasher_rust::BugPlatform;
        use gravitation_desktop::BuildIdentity;

        assert_eq!(android_abi_for_arch("aarch64"), "arm64-v8a");
        assert_eq!(android_abi_for_arch("arm"), "armeabi-v7a");
        assert_eq!(android_abi_for_arch("x86_64"), "x86_64");
        assert_eq!(android_abi_for_arch("riscv64"), "unknown");

        assert_eq!(
            android_gpu_backend_tag(Some("Mali-G52 MC2 (Vulkan, IntegratedGpu)")),
            Some("gpu:vulkan")
        );
        assert_eq!(
            android_gpu_backend_tag(Some("PowerVR Rogue GE8300 (OpenGL ES 3.2)")),
            Some("gpu:gles")
        );
        assert_eq!(android_gpu_backend_tag(Some("   ")), None);
        assert_eq!(android_gpu_backend_tag(None), None);

        let internal_dir = PathBuf::from("/data/user/0/app.gravitation.mobile/files");
        let vulkan_cfg = android_bug_smasher_config(
            "https://api.bugsmasher.dev/",
            "bsk_android_super_secret_key",
            Some(internal_dir.clone()),
            Some("Mali-G52 MC2 (Vulkan, IntegratedGpu)"),
        )
        .with_project_id(Some("proj_grav_android".to_owned()));

        assert_eq!(vulkan_cfg.runtime_config.platform, BugPlatform::Android);
        assert_eq!(vulkan_cfg.sdk_config.platform, BugPlatform::Android);
        assert!(vulkan_cfg.touch_friendly);
        assert_eq!(vulkan_cfg.runtime_config.touch_friendly, Some(true));
        assert_eq!(vulkan_cfg.arch, std::env::consts::ARCH);
        assert_eq!(vulkan_cfg.abi, android_abi_for_arch(std::env::consts::ARCH));
        assert_eq!(
            vulkan_cfg.sdk_config.project_id.as_deref(),
            Some("proj_grav_android")
        );
        assert_eq!(
            vulkan_cfg.log_path,
            Some(PathBuf::from(
                "/data/user/0/app.gravitation.mobile/files/gravitation.log"
            ))
        );
        assert_eq!(
            vulkan_cfg.dump_dir,
            Some(PathBuf::from(
                "/data/user/0/app.gravitation.mobile/files/dumps"
            ))
        );
        assert!(vulkan_cfg
            .sdk_config
            .default_tags
            .contains(&"android".to_owned()));
        assert!(vulkan_cfg
            .sdk_config
            .default_tags
            .contains(&format!("arch:{}", std::env::consts::ARCH)));
        assert!(vulkan_cfg
            .sdk_config
            .default_tags
            .contains(&format!("abi:{}", vulkan_cfg.abi)));
        assert!(vulkan_cfg
            .sdk_config
            .default_tags
            .contains(&format!("min-sdk:{MIN_SDK_VERSION}")));
        assert!(vulkan_cfg
            .sdk_config
            .default_tags
            .contains(&"gpu:vulkan".to_owned()));

        // Debug output must redact the ingest key in both runtime and SDK config fields.
        let debug_repr = format!("{vulkan_cfg:?}");
        assert!(!debug_repr.contains("bsk_android_super_secret_key"));
        assert!(debug_repr.contains("[REDACTED]"));

        // Verify GLES adapter variant also tags gpu:gles and builds a touch-friendly DesktopBugSmasher.
        let gles_cfg = android_bug_smasher_config(
            "http://127.0.0.1:8080",
            "bsk_gles_secret",
            Some(internal_dir),
            Some("Mali-G52 (GLES 3.2)"),
        );
        assert!(gles_cfg
            .sdk_config
            .default_tags
            .contains(&"gpu:gles".to_owned()));
        let bs = gles_cfg.into_bug_smasher(BuildIdentity::current());
        assert!(bs.is_configured());
        assert_eq!(bs.platform(), BugPlatform::Android);
        assert!(bs.is_touch_friendly());
        assert_eq!(bs.gpu_backend(), "GLES (Android)");
        assert_eq!(bs.adapter_summary(), Some("Mali-G52 (GLES 3.2)"));
        assert!(bs.default_tags().contains(&"gpu:gles".to_owned()));
    }

    #[test]
    fn android_bug_smasher_from_env_values_is_dormant_when_unset() {
        use gravitation_desktop::bug_smasher_rust::BugPlatform;
        use gravitation_desktop::BuildIdentity;

        let internal_dir = PathBuf::from("/data/user/0/app.gravitation.mobile/files");
        let mut dormant = android_bug_smasher_from_env_values(
            None,
            None,
            None,
            Some(internal_dir.clone()),
            Some("Mali-G52 MC2 (Vulkan)"),
            BuildIdentity::current(),
        );
        assert!(!dormant.is_configured());
        assert_eq!(dormant.platform(), BugPlatform::Android);
        assert!(dormant.is_touch_friendly());
        assert!(!dormant.is_pill_visible());
        assert!(!dormant.open_modal());
        assert_eq!(
            dormant.log_path(),
            Some(
                PathBuf::from("/data/user/0/app.gravitation.mobile/files/gravitation.log")
                    .as_path()
            )
        );
        assert_eq!(
            dormant.dump_dir(),
            Some(PathBuf::from("/data/user/0/app.gravitation.mobile/files/dumps").as_path())
        );

        let configured = android_bug_smasher_from_env_values(
            Some("http://127.0.0.1:8080/"),
            Some("bsk_env_android_key"),
            Some("proj_fire_hd10"),
            Some(internal_dir),
            Some("Mali-G52 MC2 (Vulkan)"),
            BuildIdentity::current(),
        );
        assert!(configured.is_configured());
        assert_eq!(configured.platform(), BugPlatform::Android);
        assert!(configured.is_touch_friendly());
        assert!(configured.is_pill_visible());
    }
}
