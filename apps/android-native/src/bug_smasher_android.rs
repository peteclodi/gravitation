//! Android-specific Bug Smasher capture configuration and app-private path resolution.
//!
//! Strictly preserves zero-WebView, zero-AndroidX, multi-ABI (`arm64-v8a`, `armeabi-v7a`, `x86_64`),
//! and `minSdk 26` invariants. All logs and crash dumps live strictly inside Android's app-private
//! internal files directory (`internal_data_dir`) so zero external storage permissions are needed.

use std::fmt;
use std::path::PathBuf;

use gravitation_desktop::bug_smasher_rust::{BugPlatform, BugSmasherConfig};
use gravitation_desktop::{BugSmasherRuntimeConfig, BuildIdentity, DesktopBugSmasher};

use crate::MIN_SDK_VERSION;

/// Resolve the persistent breadcrumb log path inside Android's private internal app files directory.
pub fn resolve_android_log_path(internal_data_dir: Option<PathBuf>) -> Option<PathBuf> {
    internal_data_dir.map(|dir| dir.join("gravitation.log"))
}

/// Resolve the crash dump directory inside Android's private internal app files directory.
pub fn resolve_android_dump_dir(internal_data_dir: Option<PathBuf>) -> Option<PathBuf> {
    internal_data_dir.map(|dir| dir.join("dumps"))
}

/// Maps a Rust `std::env::consts::ARCH` target architecture string to its Android ABI identifier.
pub const fn android_abi_for_arch(arch: &str) -> &'static str {
    let bytes = arch.as_bytes();
    if bytes_eq(bytes, b"aarch64") {
        "arm64-v8a"
    } else if bytes_eq(bytes, b"arm") {
        "armeabi-v7a"
    } else if bytes_eq(bytes, b"x86_64") {
        "x86_64"
    } else {
        "unknown"
    }
}

/// Derives a normalized Android GPU backend tag (`gpu:vulkan`, `gpu:gles`, or `gpu:android`) from a
/// `wgpu` adapter summary string.
pub fn android_gpu_backend_tag(adapter_summary: Option<&str>) -> Option<&'static str> {
    let summary = adapter_summary
        .map(str::trim)
        .filter(|value| !value.is_empty())?;
    let lower = summary.to_ascii_lowercase();
    if lower.contains("vulkan") {
        Some("gpu:vulkan")
    } else if lower.contains("gles") || lower.contains("opengl") || lower.contains("gl") {
        Some("gpu:gles")
    } else {
        Some("gpu:android")
    }
}

const fn bytes_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// Touch-friendly Android Bug Smasher capture configuration backed by app-private internal storage.
#[derive(Clone)]
pub struct AndroidBugSmasherConfig {
    /// Runtime config forwarded to [`DesktopBugSmasher::for_android`].
    pub runtime_config: BugSmasherRuntimeConfig,
    /// Equivalent low-level [`BugSmasherConfig`] with `BugPlatform::Android` and ABI/GPU tags.
    pub sdk_config: BugSmasherConfig,
    /// Always `true` on Android for `>= 44pt` touch-friendly pill and modal buttons.
    pub touch_friendly: bool,
    /// Compile-time Rust target architecture (`std::env::consts::ARCH`).
    pub arch: &'static str,
    /// Android ABI identifier (`arm64-v8a`, `armeabi-v7a`, or `x86_64`).
    pub abi: &'static str,
    /// App-private internal log file path (`<internal_data_dir>/gravitation.log`).
    pub log_path: Option<PathBuf>,
    /// App-private internal crash dump directory (`<internal_data_dir>/dumps`).
    pub dump_dir: Option<PathBuf>,
    /// Optional Vulkan / GLES adapter summary string.
    pub adapter_summary: Option<String>,
}

impl fmt::Debug for AndroidBugSmasherConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AndroidBugSmasherConfig")
            .field("runtime_config", &self.runtime_config)
            .field("sdk_config", &self.sdk_config)
            .field("touch_friendly", &self.touch_friendly)
            .field("arch", &self.arch)
            .field("abi", &self.abi)
            .field("log_path", &self.log_path)
            .field("dump_dir", &self.dump_dir)
            .field("adapter_summary", &self.adapter_summary)
            .finish()
    }
}

impl AndroidBugSmasherConfig {
    /// Sets an optional explicit Bug Smasher project identifier.
    #[must_use]
    pub fn with_project_id(mut self, project_id: Option<String>) -> Self {
        let clean = project_id
            .map(|id| id.trim().to_owned())
            .filter(|id| !id.is_empty());
        self.runtime_config = self.runtime_config.with_project_id(clean.clone());
        self.sdk_config.project_id = clean;
        self
    }

    /// Constructs a touch-friendly Android [`DesktopBugSmasher`] using [`DesktopBugSmasher::for_android`].
    pub fn build_bug_smasher(&self, build_identity: BuildIdentity) -> DesktopBugSmasher {
        let bs = DesktopBugSmasher::for_android(
            Some(self.runtime_config.clone()),
            build_identity,
            self.log_path.clone(),
            self.dump_dir.clone(),
            self.adapter_summary.as_deref(),
        );
        apply_android_custom_state(&bs, self.abi, self.touch_friendly);
        bs
    }

    /// Consumes this configuration to construct a touch-friendly Android [`DesktopBugSmasher`].
    pub fn into_bug_smasher(self, build_identity: BuildIdentity) -> DesktopBugSmasher {
        self.build_bug_smasher(build_identity)
    }
}

/// Constructs a touch-friendly Android Bug Smasher configuration tagged with `BugPlatform::Android`,
/// `touch_friendly: true`, target ABI metadata from `std::env::consts::ARCH`, optional Vulkan/GLES
/// adapter tags, and app-private internal log/dump paths.
pub fn android_bug_smasher_config(
    endpoint: impl Into<String>,
    ingest_key: impl Into<String>,
    internal_data_dir: Option<PathBuf>,
    adapter_summary: Option<&str>,
) -> AndroidBugSmasherConfig {
    let clean_endpoint = endpoint.into().trim().trim_end_matches('/').to_owned();
    let clean_key = ingest_key.into().trim().to_owned();
    let arch = std::env::consts::ARCH;
    let abi = android_abi_for_arch(arch);
    let log_path = resolve_android_log_path(internal_data_dir.clone());
    let dump_dir = resolve_android_dump_dir(internal_data_dir);
    let clean_adapter = adapter_summary
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);

    let mut android_tags = vec![
        "android".to_owned(),
        format!("arch:{arch}"),
        format!("abi:{abi}"),
        format!("min-sdk:{MIN_SDK_VERSION}"),
    ];
    if let Some(gpu_tag) = android_gpu_backend_tag(clean_adapter.as_deref()) {
        android_tags.push(gpu_tag.to_owned());
    }

    let runtime_config = BugSmasherRuntimeConfig::new(clean_endpoint.clone(), clean_key.clone())
        .with_platform(BugPlatform::Android)
        .with_touch_friendly(true)
        .with_tags(android_tags.iter().cloned());

    let identity = BuildIdentity::current();
    let mut sdk_config = BugSmasherConfig::new(clean_endpoint, clean_key);
    sdk_config.platform = BugPlatform::Android;
    sdk_config.app_version = Some(identity.app_version.clone());
    sdk_config.commit_sha = Some(identity.commit_sha.clone());
    sdk_config.default_tags = vec![
        "gravitation".to_owned(),
        format!("run:{}", identity.run_id.trim()),
    ];
    for tag in android_tags {
        if !sdk_config.default_tags.contains(&tag) {
            sdk_config.default_tags.push(tag);
        }
    }

    AndroidBugSmasherConfig {
        runtime_config,
        sdk_config,
        touch_friendly: true,
        arch,
        abi,
        log_path,
        dump_dir,
        adapter_summary: clean_adapter,
    }
}

/// Initializes Android Bug Smasher from process environment variables (`BUG_SMASHER_ENDPOINT` /
/// `BUG_SMASHER_INGEST_KEY` / optional `BUG_SMASHER_PROJECT_ID`).
///
/// Returns a gracefully dormant instance when unset so offline Fire HD 10 / Chromebook play never
/// stalls, allocates network threads, or logs errors.
pub fn android_bug_smasher_from_env(
    internal_data_dir: Option<PathBuf>,
    adapter_summary: Option<&str>,
) -> DesktopBugSmasher {
    let endpoint = std::env::var(gravitation_desktop::bug_smasher::ENV_ENDPOINT).ok();
    let ingest_key = std::env::var(gravitation_desktop::bug_smasher::ENV_INGEST_KEY).ok();
    let project_id = std::env::var(gravitation_desktop::bug_smasher::ENV_PROJECT_ID).ok();
    android_bug_smasher_from_env_values(
        endpoint.as_deref(),
        ingest_key.as_deref(),
        project_id.as_deref(),
        internal_data_dir,
        adapter_summary,
        BuildIdentity::current(),
    )
}

/// Pure testable Android Bug Smasher initializer from optional environment variable values.
pub fn android_bug_smasher_from_env_values(
    endpoint: Option<&str>,
    ingest_key: Option<&str>,
    project_id: Option<&str>,
    internal_data_dir: Option<PathBuf>,
    adapter_summary: Option<&str>,
    build_identity: BuildIdentity,
) -> DesktopBugSmasher {
    let Some(parsed) = BugSmasherRuntimeConfig::from_env_values(endpoint, ingest_key, project_id)
    else {
        return DesktopBugSmasher::for_android(
            None,
            build_identity,
            resolve_android_log_path(internal_data_dir.clone()),
            resolve_android_dump_dir(internal_data_dir),
            adapter_summary,
        );
    };

    android_bug_smasher_config(
        parsed.endpoint,
        parsed.ingest_key,
        internal_data_dir,
        adapter_summary,
    )
    .with_project_id(parsed.project_id)
    .into_bug_smasher(build_identity)
}

fn apply_android_custom_state(bs: &DesktopBugSmasher, abi: &str, touch_friendly: bool) {
    if let Some(client) = bs.client() {
        client.set_custom_state("android_abi", abi);
        client.set_custom_state("android_min_sdk", i64::from(MIN_SDK_VERSION));
        client.set_custom_state("touch_friendly", touch_friendly);
    }
}
