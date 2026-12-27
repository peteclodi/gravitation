//! Native Bug Smasher integration for `gravitation-desktop` (Windows DX12/Vulkan/GL & Linux).
//!
//! Coordinates optional environment-driven SDK initialization (dormant by default when
//! `BUG_SMASHER_ENDPOINT` / `BUG_SMASHER_INGEST_KEY` are unset), `diag.rs` breadcrumb log tailing,
//! Windows `MDMP` minidump discovery, `wgpu` adapter & `BuildIdentity` metadata, live simulation
//! state snapshots, `F9` / floating-pill / HUD capture triggers, and non-blocking `wgpu`
//! framebuffer PNG capture.

use std::fmt;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use bug_smasher_rust::{
    AttributeValue, BugPlatform, BugSmasherClient, BugSmasherConfig, BugSmasherEguiWidget,
    BugSmasherWidgetConfig, EnvironmentInfo, LogLevel, WidgetAction, MAX_ARTIFACT_BYTES,
    MINIDUMP_MAGIC,
};
use gravitation_hud::egui;
use serde::{Deserialize, Serialize};

use crate::diag;
use crate::updater::BuildIdentity;

/// Environment variable configuring the Bug Smasher API base URL (e.g. `https://api.example.com`).
pub const ENV_ENDPOINT: &str = "BUG_SMASHER_ENDPOINT";
/// Environment variable configuring the project ingest API key (`X-Bug-Smasher-Key`).
pub const ENV_INGEST_KEY: &str = "BUG_SMASHER_INGEST_KEY";
/// Optional environment variable configuring an explicit Bug Smasher project identifier.
pub const ENV_PROJECT_ID: &str = "BUG_SMASHER_PROJECT_ID";

/// Maximum trailing bytes read from `gravitation.log` per bug report (256 KiB).
pub const DEFAULT_LOG_TAIL_BYTES: usize = 256 * 1024;
/// Maximum Windows minidump size attached per bug report (10 MiB SDK artifact cap).
pub const DEFAULT_MAX_MINIDUMP_BYTES: usize = MAX_ARTIFACT_BYTES;

/// Runtime configuration parsed from optional environment variables or injected programmatically.
#[derive(Clone, PartialEq, Eq)]
pub struct BugSmasherRuntimeConfig {
    pub endpoint: String,
    pub ingest_key: String,
    pub project_id: Option<String>,
    pub platform: BugPlatform,
    pub touch_friendly: Option<bool>,
    pub extra_tags: Vec<String>,
}

impl fmt::Debug for BugSmasherRuntimeConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BugSmasherRuntimeConfig")
            .field("endpoint", &self.endpoint)
            .field("ingest_key", &"[REDACTED]")
            .field("project_id", &self.project_id)
            .field("platform", &self.platform)
            .field("touch_friendly", &self.touch_friendly)
            .field("extra_tags", &self.extra_tags)
            .finish()
    }
}

impl BugSmasherRuntimeConfig {
    /// Creates an explicit runtime configuration targeting the current native platform.
    pub fn new(endpoint: impl Into<String>, ingest_key: impl Into<String>) -> Self {
        Self {
            endpoint: endpoint.into(),
            ingest_key: ingest_key.into(),
            project_id: None,
            platform: default_native_platform(),
            touch_friendly: None,
            extra_tags: Vec::new(),
        }
    }

    /// Overrides the reported [`BugPlatform`] (e.g. `BugPlatform::Android` for Phase 9).
    #[must_use]
    pub const fn with_platform(mut self, platform: BugPlatform) -> Self {
        self.platform = platform;
        self
    }

    /// Overrides whether the floating `egui` trigger pill uses larger touch-friendly targets.
    #[must_use]
    pub const fn with_touch_friendly(mut self, touch_friendly: bool) -> Self {
        self.touch_friendly = Some(touch_friendly);
        self
    }

    /// Appends a single default tag attached to every submitted report (deduplicated).
    #[must_use]
    pub fn with_tag(mut self, tag: impl Into<String>) -> Self {
        let trimmed = tag.into().trim().to_owned();
        if !trimmed.is_empty() && !self.extra_tags.contains(&trimmed) {
            self.extra_tags.push(trimmed);
        }
        self
    }

    /// Appends multiple default tags attached to every submitted report (deduplicated).
    #[must_use]
    pub fn with_tags<I, S>(mut self, tags: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        for tag in tags {
            self = self.with_tag(tag);
        }
        self
    }

    /// Sets an optional explicit Bug Smasher project ID.
    #[must_use]
    pub fn with_project_id(mut self, project_id: Option<String>) -> Self {
        self.project_id = project_id
            .map(|id| id.trim().to_owned())
            .filter(|id| !id.is_empty());
        self
    }

    /// Reads `BUG_SMASHER_ENDPOINT` and `BUG_SMASHER_INGEST_KEY` from the process environment.
    ///
    /// Returns `None` gracefully when unconfigured or invalid so standard players experience
    /// zero background network calls, errors, or startup latency.
    pub fn from_env() -> Option<Self> {
        let endpoint = std::env::var(ENV_ENDPOINT).ok();
        let ingest_key = std::env::var(ENV_INGEST_KEY).ok();
        let project_id = std::env::var(ENV_PROJECT_ID).ok();
        Self::from_env_values(
            endpoint.as_deref(),
            ingest_key.as_deref(),
            project_id.as_deref(),
        )
    }

    /// Pure parser for environment variable values (testable without mutating process env).
    pub fn from_env_values(
        endpoint: Option<&str>,
        ingest_key: Option<&str>,
        project_id: Option<&str>,
    ) -> Option<Self> {
        let clean_endpoint = endpoint?.trim().trim_end_matches('/');
        let clean_key = ingest_key?.trim();
        if clean_endpoint.is_empty() || clean_key.is_empty() {
            return None;
        }
        if !clean_endpoint.starts_with("http://") && !clean_endpoint.starts_with("https://") {
            return None;
        }
        let clean_project = project_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);

        Some(Self {
            endpoint: clean_endpoint.to_owned(),
            ingest_key: clean_key.to_owned(),
            project_id: clean_project,
            platform: default_native_platform(),
            touch_friendly: None,
            extra_tags: Vec::new(),
        })
    }
}

/// Returns the default native [`BugPlatform`] for the current compilation target.
pub const fn default_native_platform() -> BugPlatform {
    resolve_platform(std::env::consts::OS)
}

/// Maps a Rust `std::env::consts::OS` string to the corresponding [`BugPlatform`].
pub const fn resolve_platform(target_os: &str) -> BugPlatform {
    let bytes = target_os.as_bytes();
    if bytes_eq(bytes, b"windows") {
        BugPlatform::Windows
    } else if bytes_eq(bytes, b"android") {
        BugPlatform::Android
    } else {
        BugPlatform::Desktop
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

/// Builds a [`wgpu::AdapterInfo`] summary string suitable for `environment.gpuRenderer`.
pub fn format_adapter_summary(info: &wgpu::AdapterInfo) -> String {
    if info.driver.is_empty() {
        format!("{} ({:?}, {:?})", info.name, info.backend, info.device_type)
    } else if info.driver_info.is_empty() {
        format!(
            "{} ({:?}, {:?}, driver={})",
            info.name, info.backend, info.device_type, info.driver
        )
    } else {
        format!(
            "{} ({:?}, {:?}, driver={} {})",
            info.name, info.backend, info.device_type, info.driver, info.driver_info
        )
    }
}

/// Constructs an [`EnvironmentInfo`] populated with platform, OS/arch, [`BuildIdentity`],
/// and optional `wgpu` GPU adapter summary.
///
/// Accepts an explicit `platform` so desktop callers pass [`BugPlatform::Windows`] /
/// [`BugPlatform::Desktop`] while Android callers (Phase 9) can pass [`BugPlatform::Android`].
pub fn build_environment_info(
    platform: BugPlatform,
    build_identity: &BuildIdentity,
    adapter_info_summary: Option<&str>,
) -> EnvironmentInfo {
    let version = {
        let trimmed = build_identity.app_version.trim();
        if trimmed.is_empty() {
            env!("CARGO_PKG_VERSION").to_owned()
        } else {
            trimmed.to_owned()
        }
    };
    let short_sha = build_identity.short_sha();
    let run_id = {
        let trimmed = build_identity.run_id.trim();
        if trimmed.is_empty() {
            "local"
        } else {
            trimmed
        }
    };

    let mut env = EnvironmentInfo::detect(platform, Some(version.clone()));
    env.os_name = Some(std::env::consts::OS.to_owned());
    env.os_version = Some(format!(
        "{}/{}",
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
    env.user_agent = Some(format!(
        "Gravitation/{version} ({}; {}; commit={short_sha}; buildRunId={run_id})",
        std::env::consts::OS,
        std::env::consts::ARCH,
    ));
    env.gpu_renderer = adapter_info_summary
        .map(str::trim)
        .filter(|summary| !summary.is_empty())
        .map(str::to_owned);
    env
}

/// Finds the newest valid Windows `MDMP` minidump (`*.dmp`) inside `dump_dir`.
///
/// Rejects paths containing `..` traversal components, non-regular files, oversized files
/// (`> MAX_ARTIFACT_BYTES`), and files lacking the 4-byte `MDMP` magic header.
pub fn latest_minidump_path(dump_dir: &Path) -> Option<PathBuf> {
    if dump_dir.as_os_str().is_empty() || contains_parent_traversal(dump_dir) {
        return None;
    }
    let entries = fs::read_dir(dump_dir).ok()?;

    let mut newest: Option<(SystemTime, String, PathBuf)> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        if contains_parent_traversal(&path) {
            continue;
        }
        let is_dmp = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("dmp"));
        if !is_dmp {
            continue;
        }
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let len = meta.len();
        let max_u64 = u64::try_from(MAX_ARTIFACT_BYTES).unwrap_or(u64::MAX);
        if len < 4 || len > max_u64 {
            continue;
        }
        if !has_valid_mdmp_magic(&path) {
            continue;
        }

        let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_owned();

        let is_newer = match &newest {
            None => true,
            Some((best_time, best_name, _)) => {
                modified > *best_time || (modified == *best_time && name > *best_name)
            }
        };
        if is_newer {
            newest = Some((modified, name, path));
        }
    }

    newest.map(|(_, _, path)| path)
}

fn contains_parent_traversal(path: &Path) -> bool {
    path.components()
        .any(|component| matches!(component, Component::ParentDir))
}

fn has_valid_mdmp_magic(path: &Path) -> bool {
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    let mut magic = [0_u8; 4];
    file.read_exact(&mut magic).is_ok() && magic == MINIDUMP_MAGIC
}

/// Snapshot of live simulation & renderer runtime state attached as `custom-state.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SimulationStateSnapshot {
    pub body_count: usize,
    pub sim_time_days: f64,
    pub relativity_mode: String,
    pub camera_mode: String,
    pub quality_tier: String,
    pub gpu_backend: String,
    pub scenario: String,
    pub paused: bool,
    pub days_per_second: f64,
}

impl SimulationStateSnapshot {
    /// Serializes this snapshot to a [`serde_json::Value`] JSON object.
    pub fn to_json_value(&self) -> serde_json::Value {
        serde_json::to_value(self).unwrap_or_else(|_| serde_json::json!({}))
    }
}

/// Summary of diagnostics staged during [`DesktopBugSmasher::attach_diagnostics`].
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct DiagnosticsAttachSummary {
    pub log_file_bytes: Option<usize>,
    pub minidump_path: Option<PathBuf>,
    pub minidump_bytes: Option<usize>,
    pub custom_state_keys: usize,
}

/// Native Bug Smasher coordinator owned by [`crate::AppSession`].
///
/// Wraps an optional [`BugSmasherClient`] (dormant when unconfigured) alongside
/// [`BugSmasherEguiWidget`] (`F9` trigger, floating pill, capture modal) and
/// pending framebuffer capture state.
#[derive(Debug)]
pub struct DesktopBugSmasher {
    client: Option<BugSmasherClient>,
    widget: BugSmasherEguiWidget,
    build_identity: BuildIdentity,
    platform: BugPlatform,
    touch_friendly: bool,
    default_tags: Vec<String>,
    adapter_summary: Option<String>,
    gpu_backend: String,
    viewport_width: Option<u32>,
    viewport_height: Option<u32>,
    device_pixel_ratio: Option<f64>,
    log_path: Option<PathBuf>,
    dump_dir: Option<PathBuf>,
    pending_screenshot: bool,
    show_pill_when_configured: bool,
}

impl DesktopBugSmasher {
    /// Initializes Bug Smasher from process environment variables (`BUG_SMASHER_ENDPOINT` &
    /// `BUG_SMASHER_INGEST_KEY`), staying dormant when unset.
    pub fn from_env(build_identity: BuildIdentity) -> Self {
        Self::from_config(BugSmasherRuntimeConfig::from_env(), build_identity)
    }

    /// Creates an explicitly dormant instance with no network client.
    pub fn dormant(build_identity: BuildIdentity) -> Self {
        Self::from_config(None, build_identity)
    }

    /// Initializes Bug Smasher tailored for Android (`BugPlatform::Android`, touch-friendly
    /// trigger targets, and app-private internal log/dump paths).
    ///
    /// Stays gracefully dormant when `config` is `None`.
    pub fn for_android(
        config: Option<BugSmasherRuntimeConfig>,
        build_identity: BuildIdentity,
        log_path: Option<PathBuf>,
        dump_dir: Option<PathBuf>,
        adapter_summary: Option<&str>,
    ) -> Self {
        let mut bs = match config {
            Some(cfg) => {
                let android_cfg = cfg
                    .with_platform(BugPlatform::Android)
                    .with_touch_friendly(true);
                Self::from_config(Some(android_cfg), build_identity)
            }
            None => Self::new_unconfigured(build_identity, BugPlatform::Android)
                .with_touch_friendly(true),
        };
        bs.set_paths(log_path, dump_dir);
        if let Some(summary) = adapter_summary
            .map(str::trim)
            .filter(|summary| !summary.is_empty())
        {
            let lower = summary.to_ascii_lowercase();
            bs.gpu_backend = if lower.contains("vulkan") {
                "Vulkan (Android)".to_owned()
            } else if lower.contains("gles") || lower.contains("opengl") || lower.contains("gl") {
                "GLES (Android)".to_owned()
            } else {
                "Android GPU".to_owned()
            };
            bs.adapter_summary = Some(summary.to_owned());
            bs.sync_environment_to_client();
        }
        bs
    }

    /// Initializes Bug Smasher from an optional [`BugSmasherRuntimeConfig`].
    pub fn from_config(
        config: Option<BugSmasherRuntimeConfig>,
        build_identity: BuildIdentity,
    ) -> Self {
        let Some(cfg) = config else {
            return Self::new_unconfigured(build_identity, default_native_platform());
        };

        let platform = cfg.platform;
        let touch_friendly = cfg
            .touch_friendly
            .unwrap_or(platform == BugPlatform::Android);
        let mut sdk_config = BugSmasherConfig::new(cfg.endpoint, cfg.ingest_key);
        sdk_config.project_id = cfg.project_id;
        sdk_config.platform = platform;
        sdk_config.app_version = Some(build_identity.app_version.clone());
        sdk_config.commit_sha = Some(build_identity.commit_sha.clone());
        let mut default_tags = vec![
            "gravitation".to_owned(),
            format!("run:{}", build_identity.run_id.trim()),
        ];
        for tag in cfg.extra_tags {
            if !default_tags.contains(&tag) {
                default_tags.push(tag);
            }
        }
        sdk_config.default_tags.clone_from(&default_tags);

        match BugSmasherClient::new(sdk_config) {
            Ok(client) => {
                let mut bs = Self::with_client(client, build_identity, platform)
                    .with_touch_friendly(touch_friendly);
                bs.default_tags = default_tags;
                bs
            }
            Err(err) => {
                diag::log_warn(&format!(
                    "Bug Smasher disabled due to invalid configuration: {err}"
                ));
                Self::new_unconfigured(build_identity, platform).with_touch_friendly(touch_friendly)
            }
        }
    }

    /// Wraps an already-constructed [`BugSmasherClient`] (supports custom transports & tests).
    pub fn with_client(
        client: BugSmasherClient,
        build_identity: BuildIdentity,
        platform: BugPlatform,
    ) -> Self {
        let env = build_environment_info(platform, &build_identity, None);
        client.set_environment(env);
        apply_build_identity_custom_state(&client, &build_identity, None, None);
        client.log(
            LogLevel::Info,
            "bug_smasher",
            format!(
                "Gravitation native diagnostics initialized (v{}, commit={})",
                build_identity.app_version,
                build_identity.short_sha()
            ),
        );

        let touch_friendly = platform == BugPlatform::Android;
        let widget = BugSmasherEguiWidget::new(BugSmasherWidgetConfig {
            touch_friendly,
            ..BugSmasherWidgetConfig::default()
        });

        Self {
            client: Some(client),
            widget,
            build_identity,
            platform,
            touch_friendly,
            default_tags: Vec::new(),
            adapter_summary: None,
            gpu_backend: "uninitialized".to_owned(),
            viewport_width: None,
            viewport_height: None,
            device_pixel_ratio: None,
            log_path: None,
            dump_dir: None,
            pending_screenshot: false,
            show_pill_when_configured: true,
        }
    }

    fn new_unconfigured(build_identity: BuildIdentity, platform: BugPlatform) -> Self {
        let touch_friendly = platform == BugPlatform::Android;
        Self {
            client: None,
            widget: BugSmasherEguiWidget::new(BugSmasherWidgetConfig {
                touch_friendly,
                ..BugSmasherWidgetConfig::default()
            }),
            build_identity,
            platform,
            touch_friendly,
            default_tags: Vec::new(),
            adapter_summary: None,
            gpu_backend: "uninitialized".to_owned(),
            viewport_width: None,
            viewport_height: None,
            device_pixel_ratio: None,
            log_path: None,
            dump_dir: None,
            pending_screenshot: false,
            show_pill_when_configured: true,
        }
    }

    /// Configures touch-friendly sizing (`>= 44pt` pill/button targets) on the `egui` widget.
    #[must_use]
    pub fn with_touch_friendly(mut self, touch_friendly: bool) -> Self {
        if self.touch_friendly != touch_friendly {
            self.touch_friendly = touch_friendly;
            self.widget = BugSmasherEguiWidget::new(BugSmasherWidgetConfig {
                touch_friendly,
                ..BugSmasherWidgetConfig::default()
            });
        }
        self
    }

    /// Returns `true` when touch-friendly `egui` trigger targets are enabled.
    pub const fn is_touch_friendly(&self) -> bool {
        self.touch_friendly
    }

    /// Returns the configured [`BugPlatform`].
    pub const fn platform(&self) -> BugPlatform {
        self.platform
    }

    /// Returns the default tags configured on the underlying Bug Smasher SDK client.
    pub fn default_tags(&self) -> &[String] {
        &self.default_tags
    }

    /// Returns the configured log file path override, if any.
    pub fn log_path(&self) -> Option<&Path> {
        self.log_path.as_deref()
    }

    /// Returns the configured dump directory override, if any.
    pub fn dump_dir(&self) -> Option<&Path> {
        self.dump_dir.as_deref()
    }

    /// Returns the configured GPU adapter summary string, if any.
    pub fn adapter_summary(&self) -> Option<&str> {
        self.adapter_summary.as_deref()
    }

    /// Returns `true` when an active [`BugSmasherClient`] is configured.
    pub fn is_configured(&self) -> bool {
        self.client.is_some()
    }

    /// Returns a reference to the underlying [`BugSmasherClient`], if configured.
    pub fn client(&self) -> Option<&BugSmasherClient> {
        self.client.as_ref()
    }

    /// Returns a reference to the `egui` reporting widget.
    pub fn widget(&self) -> &BugSmasherEguiWidget {
        &self.widget
    }

    /// Returns a mutable reference to the `egui` reporting widget.
    pub fn widget_mut(&mut self) -> &mut BugSmasherEguiWidget {
        &mut self.widget
    }

    /// Controls whether the floating trigger pill is displayed when configured.
    ///
    /// Even when hidden, `F9` and [`Self::open_modal`] remain available.
    pub fn set_pill_visible(&mut self, visible: bool) {
        self.show_pill_when_configured = visible;
    }

    /// Returns whether the floating trigger pill is configured to display.
    pub fn is_pill_visible(&self) -> bool {
        self.client.is_some() && self.show_pill_when_configured
    }

    /// Overrides the `diag.rs` log file path and crash minidump directory.
    pub fn set_paths(&mut self, log_path: Option<PathBuf>, dump_dir: Option<PathBuf>) {
        self.log_path = log_path;
        self.dump_dir = dump_dir;
    }

    /// Returns the last known GPU backend label (e.g. `"DX12 (Dx12)"` or `"Vulkan (Vulkan)"`).
    pub fn gpu_backend(&self) -> &str {
        &self.gpu_backend
    }

    /// Updates `wgpu` adapter metadata and viewport dimensions on both `EnvironmentInfo`
    /// and custom state.
    pub fn set_gpu_info(
        &mut self,
        backend_label: impl Into<String>,
        adapter_summary: impl Into<String>,
        viewport_width: u32,
        viewport_height: u32,
        scale_factor: f64,
    ) {
        self.gpu_backend = backend_label.into();
        let summary = adapter_summary.into();
        self.adapter_summary = if summary.trim().is_empty() {
            None
        } else {
            Some(summary)
        };
        self.viewport_width = Some(viewport_width);
        self.viewport_height = Some(viewport_height);
        self.device_pixel_ratio = Some(scale_factor);
        self.sync_environment_to_client();
    }

    /// Updates logical/physical viewport dimensions after a window resize.
    pub fn update_viewport(
        &mut self,
        viewport_width: u32,
        viewport_height: u32,
        scale_factor: f64,
    ) {
        self.viewport_width = Some(viewport_width);
        self.viewport_height = Some(viewport_height);
        self.device_pixel_ratio = Some(scale_factor);
        if let Some(client) = &self.client {
            client.update_environment(|env| {
                env.viewport_width = Some(viewport_width);
                env.viewport_height = Some(viewport_height);
                env.device_pixel_ratio = Some(scale_factor);
            });
        }
    }

    /// Records a breadcrumb in the in-memory SDK log ring buffer (no-op when dormant).
    pub fn log_breadcrumb(
        &self,
        level: LogLevel,
        source: impl Into<String>,
        message: impl Into<String>,
    ) {
        if let Some(client) = &self.client {
            client.log(level, source, message);
        }
    }

    /// Opens the capture modal and queues a `wgpu` framebuffer PNG capture.
    ///
    /// Returns `false` when dormant (unconfigured).
    pub fn open_modal(&mut self) -> bool {
        if self.client.is_none() {
            return false;
        }
        let action = self.widget.open();
        if action == WidgetAction::RequestScreenshot {
            self.pending_screenshot = true;
        }
        true
    }

    /// Closes the capture modal.
    pub fn close_modal(&mut self) {
        self.widget.close();
    }

    /// Returns `true` when the capture modal is currently open.
    pub fn is_modal_open(&self) -> bool {
        self.widget.is_open()
    }

    /// Returns `true` if a `wgpu` framebuffer capture has been requested for the current frame.
    pub fn has_pending_screenshot(&self) -> bool {
        self.pending_screenshot
    }

    /// Requests a framebuffer capture on the next rendered frame.
    pub fn request_screenshot(&mut self) {
        if self.client.is_some() {
            self.pending_screenshot = true;
        }
    }

    /// Consumes and returns whether a `wgpu` framebuffer capture is pending for this frame.
    pub fn take_pending_screenshot(&mut self) -> bool {
        let pending = self.pending_screenshot;
        self.pending_screenshot = false;
        pending
    }

    /// Stores freshly captured PNG bytes on the `egui` widget draft.
    pub fn set_screenshot_png(&mut self, png_bytes: Vec<u8>) {
        self.widget.set_screenshot_png(png_bytes);
    }

    /// Stages `diag.rs` breadcrumb log tail, newest valid Windows `MDMP` minidump (if present),
    /// and live simulation state JSON onto the active [`BugSmasherClient`].
    pub fn attach_diagnostics(
        &mut self,
        log_path: Option<&Path>,
        dump_dir: Option<&Path>,
        runtime_state_json: &serde_json::Value,
    ) -> DiagnosticsAttachSummary {
        let Some(client) = &self.client else {
            return DiagnosticsAttachSummary::default();
        };

        client.clear_attachments();
        apply_build_identity_custom_state(
            client,
            &self.build_identity,
            Some(&self.gpu_backend),
            self.adapter_summary.as_deref(),
        );
        apply_json_state_to_client(client, runtime_state_json);

        let mut summary = DiagnosticsAttachSummary {
            custom_state_keys: client.custom_state_count(),
            ..DiagnosticsAttachSummary::default()
        };

        if let Some(path) = log_path {
            if path.is_file() {
                match client.attach_log_file(path, DEFAULT_LOG_TAIL_BYTES) {
                    Ok(bytes) => {
                        summary.log_file_bytes = Some(bytes);
                    }
                    Err(err) => {
                        diag::log_warn(&format!(
                            "Bug Smasher skipped log attachment '{}': {err}",
                            path.display()
                        ));
                    }
                }
            }
        }

        if let Some(dir) = dump_dir {
            if let Some(minidump_path) = latest_minidump_path(dir) {
                match client.attach_minidump(&minidump_path, DEFAULT_MAX_MINIDUMP_BYTES) {
                    Ok(bytes) => {
                        summary.minidump_bytes = Some(bytes);
                        summary.minidump_path = Some(minidump_path);
                    }
                    Err(err) => {
                        diag::log_warn(&format!(
                            "Bug Smasher skipped minidump '{}': {err}",
                            minidump_path.display()
                        ));
                    }
                }
            }
        }

        summary
    }

    /// Attaches diagnostics using the configured (or default `diag.rs`) log and dump paths.
    pub fn attach_default_diagnostics(
        &mut self,
        runtime_state_json: &serde_json::Value,
    ) -> DiagnosticsAttachSummary {
        let log_path = self.log_path.clone().unwrap_or_else(diag::current_log_path);
        let dump_dir = self.dump_dir.clone().unwrap_or_else(diag::current_dump_dir);
        self.attach_diagnostics(Some(&log_path), Some(&dump_dir), runtime_state_json)
    }

    /// Renders the `egui` floating trigger pill / capture modal and handles `F9` + screenshot requests.
    ///
    /// Returns [`WidgetAction::None`] immediately when dormant so unconfigured runs incur zero UI overhead.
    pub fn show_egui(
        &mut self,
        ctx: &egui::Context,
        runtime_state_json: &serde_json::Value,
    ) -> WidgetAction {
        let Some(client) = self.client.clone() else {
            return WidgetAction::None;
        };

        let action = if self.show_pill_when_configured || self.widget.is_open() {
            self.widget.show(ctx, &client)
        } else {
            self.widget.poll_upload();
            if matches!(
                self.widget.banner(),
                bug_smasher_rust::UploadBannerState::Uploading
            ) {
                ctx.request_repaint();
            }
            if !ctx.egui_wants_keyboard_input()
                && ctx.input(|input| input.key_pressed(egui::Key::F9))
            {
                self.widget.open()
            } else {
                WidgetAction::None
            }
        };

        if action == WidgetAction::RequestScreenshot {
            self.pending_screenshot = true;
            let _ = self.attach_default_diagnostics(runtime_state_json);
        }

        action
    }

    fn sync_environment_to_client(&self) {
        let Some(client) = &self.client else {
            return;
        };
        let mut env = build_environment_info(
            self.platform,
            &self.build_identity,
            self.adapter_summary.as_deref(),
        );
        env.viewport_width = self.viewport_width;
        env.viewport_height = self.viewport_height;
        env.device_pixel_ratio = self.device_pixel_ratio;
        client.set_environment(env);
        apply_build_identity_custom_state(
            client,
            &self.build_identity,
            Some(&self.gpu_backend),
            self.adapter_summary.as_deref(),
        );
    }
}

fn apply_build_identity_custom_state(
    client: &BugSmasherClient,
    build_identity: &BuildIdentity,
    gpu_backend: Option<&str>,
    adapter_summary: Option<&str>,
) {
    client.set_custom_state("appVersion", build_identity.app_version.clone());
    client.set_custom_state("commitSha", build_identity.commit_sha.clone());
    client.set_custom_state("buildRunId", build_identity.run_id.clone());
    client.set_custom_state("os", std::env::consts::OS);
    client.set_custom_state("arch", std::env::consts::ARCH);
    if let Some(backend) = gpu_backend {
        if !backend.trim().is_empty() {
            client.set_custom_state("gpu_backend", backend);
        }
    }
    if let Some(adapter) = adapter_summary {
        if !adapter.trim().is_empty() {
            client.set_custom_state("gpu_adapter", adapter);
        }
    }
}

fn apply_json_state_to_client(client: &BugSmasherClient, value: &serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, item) in map {
                client.set_custom_state(key.clone(), json_value_to_attribute(item));
            }
        }
        other => {
            client.set_custom_state("runtime_state", other.to_string());
        }
    }
}

fn json_value_to_attribute(value: &serde_json::Value) -> AttributeValue {
    match value {
        serde_json::Value::Null => AttributeValue::Null,
        serde_json::Value::Bool(b) => AttributeValue::Bool(*b),
        serde_json::Value::Number(num) => {
            if let Some(i) = num.as_i64() {
                AttributeValue::Integer(i)
            } else if let Some(u) = num.as_u64() {
                i64::try_from(u).map_or(AttributeValue::Float(u as f64), AttributeValue::Integer)
            } else if let Some(f) = num.as_f64() {
                AttributeValue::from(f)
            } else {
                AttributeValue::Null
            }
        }
        serde_json::Value::String(s) => AttributeValue::String(s.clone()),
        serde_json::Value::Array(_) | serde_json::Value::Object(_) => {
            AttributeValue::String(value.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Duration;

    use super::*;

    static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

    fn make_temp_dir(label: &str) -> PathBuf {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "gravitation_bs_test_{}_{}_{}",
            std::process::id(),
            seq,
            label
        ));
        let _ = fs::create_dir_all(&dir);
        dir
    }

    fn sample_identity() -> BuildIdentity {
        BuildIdentity {
            app_version: "2.0.42".to_owned(),
            commit_sha: "abcdef1234567890abcdef1234567890abcdef12".to_owned(),
            run_id: "987654321".to_owned(),
            built_at: "2026-12-27T17:26:29Z".to_owned(),
        }
    }

    #[test]
    fn runtime_config_is_dormant_when_unset_or_invalid_and_redacts_debug() {
        assert_eq!(
            BugSmasherRuntimeConfig::from_env_values(None, None, None),
            None
        );
        assert_eq!(
            BugSmasherRuntimeConfig::from_env_values(Some("http://127.0.0.1:8080"), None, None),
            None
        );
        assert_eq!(
            BugSmasherRuntimeConfig::from_env_values(Some("  "), Some("bsk_secret"), None),
            None
        );
        assert_eq!(
            BugSmasherRuntimeConfig::from_env_values(
                Some("ftp://invalid.example.com"),
                Some("bsk_secret"),
                None
            ),
            None
        );

        let valid = BugSmasherRuntimeConfig::from_env_values(
            Some(" https://api.bugsmasher.dev/ "),
            Some(" bsk_top_secret_123 "),
            Some(" proj_grav "),
        )
        .expect("valid config");
        assert_eq!(valid.endpoint, "https://api.bugsmasher.dev");
        assert_eq!(valid.ingest_key, "bsk_top_secret_123");
        assert_eq!(valid.project_id.as_deref(), Some("proj_grav"));

        let debug = format!("{valid:?}");
        assert!(!debug.contains("bsk_top_secret_123"));
        assert!(debug.contains("[REDACTED]"));

        // Unconfigured DesktopBugSmasher stays completely dormant.
        let mut dormant = DesktopBugSmasher::dormant(sample_identity());
        assert!(!dormant.is_configured());
        assert!(!dormant.is_pill_visible());
        assert!(!dormant.open_modal());
        assert!(!dormant.has_pending_screenshot());
    }

    #[test]
    fn environment_info_maps_windows_desktop_and_android_overrides() {
        assert_eq!(resolve_platform("windows"), BugPlatform::Windows);
        assert_eq!(resolve_platform("linux"), BugPlatform::Desktop);
        assert_eq!(resolve_platform("macos"), BugPlatform::Desktop);
        assert_eq!(resolve_platform("android"), BugPlatform::Android);

        let id = sample_identity();
        let win_env = build_environment_info(
            BugPlatform::Windows,
            &id,
            Some("NVIDIA GeForce RTX 4070 (Dx12, DiscreteGpu)"),
        );
        assert_eq!(win_env.platform, BugPlatform::Windows);
        assert_eq!(win_env.app_version.as_deref(), Some("2.0.42"));
        assert_eq!(win_env.os_name.as_deref(), Some(std::env::consts::OS));
        assert!(win_env
            .os_version
            .as_deref()
            .is_some_and(|v| v.contains(std::env::consts::ARCH)));
        assert_eq!(
            win_env.gpu_renderer.as_deref(),
            Some("NVIDIA GeForce RTX 4070 (Dx12, DiscreteGpu)")
        );
        let ua = win_env.user_agent.as_deref().unwrap_or_default();
        assert!(ua.contains("Gravitation/2.0.42"));
        assert!(ua.contains("commit=abcdef1"));
        assert!(ua.contains("buildRunId=987654321"));

        let android_env = build_environment_info(BugPlatform::Android, &id, Some("Mali-G52 MC2"));
        assert_eq!(android_env.platform, BugPlatform::Android);
        assert_eq!(android_env.gpu_renderer.as_deref(), Some("Mali-G52 MC2"));

        let desktop_env = build_environment_info(BugPlatform::Desktop, &id, None);
        assert_eq!(desktop_env.platform, BugPlatform::Desktop);
        assert_eq!(desktop_env.gpu_renderer, None);
    }

    #[test]
    fn latest_minidump_path_picks_newest_valid_mdmp_and_ignores_corrupt_files() {
        let dir = make_temp_dir("dumps");

        // Write an older valid MDMP file.
        let older = dir.join("panic-100-1000.dmp");
        fs::write(&older, b"MDMP\x93\xa7\x00\x00older_dump_bytes").unwrap();

        // Sleep briefly so mtime ordering is distinct across filesystems.
        std::thread::sleep(Duration::from_millis(20));

        // Write a newer valid MDMP file.
        let newer = dir.join("crash-200-2000.dmp");
        fs::write(&newer, b"MDMP\x93\xa7\x00\x00newer_dump_bytes").unwrap();

        // Write an even newer corrupt .dmp lacking MDMP magic and a non-.dmp file.
        std::thread::sleep(Duration::from_millis(20));
        let corrupt = dir.join("corrupt-300-3000.dmp");
        fs::write(&corrupt, b"NOT_MDMP_GARBAGE").unwrap();
        let text_file = dir.join("notes.txt");
        fs::write(&text_file, b"MDMP_not_a_dmp_extension").unwrap();

        let chosen = latest_minidump_path(&dir);
        assert_eq!(chosen.as_deref(), Some(newer.as_path()));

        // Parent traversal path must be rejected.
        assert_eq!(latest_minidump_path(Path::new("../dumps")), None);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn attach_diagnostics_stages_log_tail_minidump_and_simulation_state_json() {
        let dir = make_temp_dir("diag_attach");
        let log_path = dir.join("gravitation.log");
        fs::write(
            &log_path,
            "[100] [INFO] Gravitation started\n[101] [WARN] user=alice@example.com token=secret999\n",
        )
        .unwrap();
        let dump_dir = dir.join("dumps");
        fs::create_dir_all(&dump_dir).unwrap();
        let dump_path = dump_dir.join("panic-42.dmp");
        let dump_bytes = b"MDMP\x93\xa7\x00\x00valid_minidump_payload";
        fs::write(&dump_path, dump_bytes).unwrap();

        let cfg = BugSmasherRuntimeConfig::new("http://127.0.0.1:9", "bsk_test_key")
            .with_platform(BugPlatform::Windows);
        let mut bs = DesktopBugSmasher::from_config(Some(cfg), sample_identity());
        bs.set_gpu_info("DX12 (Dx12)", "RTX 4070 (Dx12)", 1920, 1080, 1.5);

        let snap = SimulationStateSnapshot {
            body_count: 11,
            sim_time_days: 365.25,
            relativity_mode: "PostNewtonianFull".to_owned(),
            camera_mode: "Orbit".to_owned(),
            quality_tier: "Ultra (Tier 3)".to_owned(),
            gpu_backend: bs.gpu_backend().to_owned(),
            scenario: "Our Solar System".to_owned(),
            paused: false,
            days_per_second: 12.0,
        };
        let state_json = snap.to_json_value();
        assert_eq!(state_json["body_count"], 11);
        assert_eq!(state_json["relativity_mode"], "PostNewtonianFull");
        assert_eq!(state_json["camera_mode"], "Orbit");
        assert_eq!(state_json["quality_tier"], "Ultra (Tier 3)");
        assert_eq!(state_json["gpu_backend"], "DX12 (Dx12)");

        let summary = bs.attach_diagnostics(Some(&log_path), Some(&dump_dir), &state_json);
        assert!(summary.log_file_bytes.is_some_and(|n| n > 0));
        assert_eq!(summary.minidump_path.as_deref(), Some(dump_path.as_path()));
        assert_eq!(summary.minidump_bytes, Some(dump_bytes.len()));
        assert!(summary.custom_state_keys >= 10);

        let client = bs.client().expect("configured client");
        assert_eq!(client.attached_log_file_count(), 1);
        assert_eq!(client.attached_minidump_count(), 1);
        let custom = client.custom_state_snapshot();
        assert_eq!(custom.get("body_count"), Some(&AttributeValue::Integer(11)));
        assert_eq!(
            custom.get("commitSha"),
            Some(&AttributeValue::String(
                "abcdef1234567890abcdef1234567890abcdef12".to_owned()
            ))
        );
        assert_eq!(
            custom.get("buildRunId"),
            Some(&AttributeValue::String("987654321".to_owned()))
        );
        assert_eq!(
            custom.get("gpu_backend"),
            Some(&AttributeValue::String("DX12 (Dx12)".to_owned()))
        );

        // Repeated calls replace rather than duplicate staged disk attachments.
        let _ = bs.attach_diagnostics(Some(&log_path), Some(&dump_dir), &state_json);
        let client_after = bs.client().expect("configured client");
        assert_eq!(client_after.attached_log_file_count(), 1);
        assert_eq!(client_after.attached_minidump_count(), 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn f9_hotkey_and_request_screenshot_flag_transition_cleanly() {
        let cfg = BugSmasherRuntimeConfig::new("http://127.0.0.1:9", "bsk_test_key");
        let mut bs = DesktopBugSmasher::from_config(Some(cfg), sample_identity());
        let ctx = egui::Context::default();
        let state_json = serde_json::json!({
            "body_count": 9,
            "sim_time_days": 42.5,
            "relativity_mode": "Newtonian",
            "camera_mode": "Spaceship",
            "quality_tier": "High (Tier 2)",
            "gpu_backend": "Vulkan"
        });

        assert!(!bs.is_modal_open());
        assert!(!bs.has_pending_screenshot());

        let mut raw_input = egui::RawInput::default();
        raw_input.events.push(egui::Event::Key {
            key: egui::Key::F9,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });

        let mut action = WidgetAction::None;
        let mut out = ctx.run_ui(raw_input, |ui| {
            action = bs.show_egui(ui.ctx(), &state_json);
        });
        out.textures_delta.clear();

        assert_eq!(action, WidgetAction::RequestScreenshot);
        assert!(bs.is_modal_open());
        assert!(bs.has_pending_screenshot());
        assert!(bs.take_pending_screenshot());
        assert!(!bs.has_pending_screenshot());

        // Supply captured PNG bytes and verify widget tracks them.
        bs.set_screenshot_png(vec![0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
        assert_eq!(bs.widget().screenshot_size_bytes(), Some(8));
    }
}
