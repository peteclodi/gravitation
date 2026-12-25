//! Shared wire types matching `@bug-smasher/shared` JSON schemas 1:1.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Maximum allowed size in bytes for a single artifact (10 MiB).
pub const MAX_ARTIFACT_BYTES: usize = 10 * 1024 * 1024;

/// Maximum allowed total size in bytes across all artifacts in one bug report (25 MiB).
pub const MAX_BUG_TOTAL_BYTES: usize = 25 * 1024 * 1024;

/// Maximum number of artifacts allowed per bug report.
pub const MAX_ARTIFACTS_PER_BUG: usize = 20;

/// Platform on which the bug occurred.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BugPlatform {
    /// Browser web application.
    Web,
    /// WebAssembly target.
    Wasm,
    /// Native Windows desktop application.
    Windows,
    /// Native Android mobile/tablet application.
    Android,
    /// Generic native desktop (Linux/macOS/BSD).
    Desktop,
    /// Unclassified platform.
    Unknown,
}

impl BugPlatform {
    /// Returns the compile-time default platform for the current Rust target.
    pub const fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "android") {
            Self::Android
        } else if cfg!(target_family = "wasm") {
            Self::Wasm
        } else if cfg!(any(
            target_os = "linux",
            target_os = "macos",
            target_os = "freebsd",
            target_os = "netbsd",
            target_os = "openbsd",
            target_os = "dragonfly"
        )) {
            Self::Desktop
        } else {
            Self::Unknown
        }
    }
}

/// Severity classification of a bug report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BugSeverity {
    /// Crash, data loss, or complete blocker.
    Critical,
    /// Major broken functionality.
    High,
    /// Standard defect with workaround.
    #[default]
    Medium,
    /// Minor cosmetic or low-impact issue.
    Low,
}

impl BugSeverity {
    /// Returns all severity variants ordered from highest to lowest.
    pub const ALL: [Self; 4] = [Self::Critical, Self::High, Self::Medium, Self::Low];

    /// Human-readable display label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Critical => "Critical",
            Self::High => "High",
            Self::Medium => "Medium",
            Self::Low => "Low",
        }
    }
}

/// Accessible P1–P5 priority scale matching `@bug-smasher/shared` `BugPriority`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BugPriority {
    /// App crash, data loss, or complete blocker with no workaround.
    P1,
    /// Major feature broken or severe degradation affecting core workflows.
    P2,
    /// Functional issue with a reasonable workaround; standard triage priority.
    #[default]
    P3,
    /// Minor visual glitch or edge-case annoyance with minimal impact.
    P4,
    /// Cosmetic polish, typo, or nice-to-have enhancement.
    P5,
}

impl BugPriority {
    /// All priority variants ordered from highest (`P1`) to lowest (`P5`).
    pub const ALL: [Self; 5] = [Self::P1, Self::P2, Self::P3, Self::P4, Self::P5];

    /// Short priority code (`"P1"`..`"P5"`).
    pub const fn code(self) -> &'static str {
        match self {
            Self::P1 => "P1",
            Self::P2 => "P2",
            Self::P3 => "P3",
            Self::P4 => "P4",
            Self::P5 => "P5",
        }
    }

    /// Short human-readable label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::P1 => "Critical",
            Self::P2 => "High",
            Self::P3 => "Medium",
            Self::P4 => "Low",
            Self::P5 => "Trivial",
        }
    }

    /// Non-color textual symbol differentiating each priority level.
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::P1 => "[!!]",
            Self::P2 => "[▲]",
            Self::P3 => "[◆]",
            Self::P4 => "[●]",
            Self::P5 => "[+]",
        }
    }

    /// Plain-language explanation of when to choose this priority.
    pub const fn description(self) -> &'static str {
        match self {
            Self::P1 => "App crash, data loss, or complete blocker with no workaround.",
            Self::P2 => "Major feature broken or severe degradation affecting core workflows.",
            Self::P3 => "Functional issue with a reasonable workaround; standard triage priority.",
            Self::P4 => "Minor visual glitch or edge-case annoyance with minimal impact.",
            Self::P5 => "Cosmetic polish, typo, or nice-to-have enhancement.",
        }
    }

    /// Maps `P1`..`P5` to the backwards-compatible 4-level [`BugSeverity`].
    pub const fn to_severity(self) -> BugSeverity {
        match self {
            Self::P1 => BugSeverity::Critical,
            Self::P2 => BugSeverity::High,
            Self::P3 => BugSeverity::Medium,
            Self::P4 | Self::P5 => BugSeverity::Low,
        }
    }

    /// Maps a legacy [`BugSeverity`] onto its corresponding `P1`..`P4` priority.
    pub const fn from_severity(severity: BugSeverity) -> Self {
        match severity {
            BugSeverity::Critical => Self::P1,
            BugSeverity::High => Self::P2,
            BugSeverity::Medium => Self::P3,
            BugSeverity::Low => Self::P4,
        }
    }
}

/// Detected runtime capability matching `@bug-smasher/shared` `AppCapability`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppCapability {
    /// DOM element tree picking.
    DomInspection,
    /// Computed CSS inspection.
    ComputedCss,
    /// HTML 2D canvas surface capture.
    Canvas2d,
    /// WebGL / WebGL2 3D canvas capture.
    WebGl,
    /// WebGPU canvas capture.
    WebGpu,
    /// WebAssembly module diagnostics.
    WasmRuntime,
    /// Console / application log buffer capture.
    ConsoleLogs,
    /// HTTP network span capture.
    NetworkLogs,
    /// Native desktop/mobile framebuffer screenshot capture.
    NativeFramebuffer,
    /// Native Windows crash minidump (`.dmp`) attachment.
    CrashMinidump,
    /// Android internal/logcat breadcrumb log capture.
    AndroidLogcat,
    /// Coarse-pointer touch-friendly controls (`>= 44pt`).
    TouchInput,
}

/// High-level UI paradigm classification matching `@bug-smasher/shared` `AppParadigm`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppParadigm {
    /// Web application using standard DOM + Computed CSS.
    WebDom,
    /// Web application with WebGL/WebGPU 3D canvas and WASM runtime.
    WebCanvas3dWasm,
    /// Hybrid web app with DOM, 2D Canvas charts, and/or WASM SQLite.
    WebHybridDataApp,
    /// Native Windows desktop app built with Rust + `egui`.
    NativeWindowsEgui,
    /// Native Android mobile app built with Rust + `egui`.
    NativeAndroidEgui,
    /// Generic host application.
    Generic,
}

/// Detected host application capability profile matching `@bug-smasher/shared` `HostAppProfile`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostAppProfile {
    /// Reported platform.
    pub platform: BugPlatform,
    /// Detected UI paradigm.
    pub paradigm: AppParadigm,
    /// Active capture capabilities supported on this host.
    pub capabilities: Vec<AppCapability>,
    /// Whether touch-sized (`>= 44pt`) controls should be enforced.
    pub touch_friendly: bool,
    /// Human-readable one-line summary shown in the widget header.
    pub summary: String,
}

impl HostAppProfile {
    /// Builds the default native capability profile for the given [`BugPlatform`].
    pub fn for_native_platform(platform: BugPlatform, touch_friendly: bool) -> Self {
        match platform {
            BugPlatform::Windows => Self {
                platform,
                paradigm: AppParadigm::NativeWindowsEgui,
                capabilities: vec![
                    AppCapability::NativeFramebuffer,
                    AppCapability::ConsoleLogs,
                    AppCapability::CrashMinidump,
                ],
                touch_friendly,
                summary: "Windows Native · Framebuffer + Logs + Crash Dumps".to_owned(),
            },
            BugPlatform::Android => Self {
                platform,
                paradigm: AppParadigm::NativeAndroidEgui,
                capabilities: vec![
                    AppCapability::NativeFramebuffer,
                    AppCapability::AndroidLogcat,
                    AppCapability::ConsoleLogs,
                    AppCapability::TouchInput,
                ],
                touch_friendly: true,
                summary: "Android Native · Touch Framebuffer + Logs".to_owned(),
            },
            _ => Self {
                platform,
                paradigm: AppParadigm::Generic,
                capabilities: vec![AppCapability::NativeFramebuffer, AppCapability::ConsoleLogs],
                touch_friendly,
                summary: "Native · Framebuffer + Logs".to_owned(),
            },
        }
    }

    /// Returns `true` when the host profile includes the specified capability.
    pub fn has_capability(&self, capability: AppCapability) -> bool {
        self.capabilities.contains(&capability)
    }
}

/// Lifecycle status of a bug report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BugStatus {
    /// Newly reported and open for triage.
    Open,
    /// Actively being investigated or fixed.
    InProgress,
    /// Fix implemented and awaiting verification/closure.
    Resolved,
    /// Verified and closed.
    Closed,
    /// Closed without a code change.
    WontFix,
}

/// Category of an uploaded artifact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactKind {
    /// Visual framebuffer or window screenshot.
    Screenshot,
    /// Structured or plain-text application logs.
    AppLogs,
    /// Network request/response logs.
    NetworkLogs,
    /// WebAssembly diagnostic payload.
    WasmDiagnostics,
    /// Native crash minidump (`MDMP`).
    #[serde(rename = "minidump")]
    MiniDump,
    /// DOM tree snapshot.
    DomSnapshot,
    /// 2D/3D scene graph dump.
    SceneGraph,
    /// Custom application-defined artifact.
    Custom,
}

/// Type of UI/window target captured for the report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureTargetKind {
    /// HTML DOM element.
    DomElement,
    /// Canvas object.
    CanvasObject,
    /// Multi-object marquee selection.
    MarqueeGroup,
    /// Entire browser viewport.
    FullViewport,
    /// Native desktop or Android window surface.
    NativeWindow,
}

/// Log entry severity level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    /// Verbose trace output.
    Trace,
    /// Developer debug output.
    Debug,
    /// Informational event.
    Info,
    /// Recoverable warning.
    Warn,
    /// Error condition.
    Error,
    /// Unrecoverable or panic condition.
    Fatal,
}

/// Allowed MIME types for uploaded artifacts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ArtifactMimeType {
    /// `image/png`
    #[serde(rename = "image/png")]
    Png,
    /// `image/jpeg`
    #[serde(rename = "image/jpeg")]
    Jpeg,
    /// `image/webp`
    #[serde(rename = "image/webp")]
    Webp,
    /// `application/json`
    #[serde(rename = "application/json")]
    Json,
    /// `text/plain`
    #[serde(rename = "text/plain")]
    TextPlain,
    /// `application/gzip`
    #[serde(rename = "application/gzip")]
    Gzip,
    /// `application/x-dmp`
    #[serde(rename = "application/x-dmp")]
    MiniDump,
}

impl ArtifactMimeType {
    /// Exact HTTP `Content-Type` header string matching the backend schema.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Webp => "image/webp",
            Self::Json => "application/json",
            Self::TextPlain => "text/plain",
            Self::Gzip => "application/gzip",
            Self::MiniDump => "application/x-dmp",
        }
    }
}

/// Screen corner anchor for floating widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetCorner {
    /// Bottom-right corner of the viewport.
    #[default]
    BottomRight,
    /// Bottom-left corner of the viewport.
    BottomLeft,
    /// Top-right corner of the viewport.
    TopRight,
    /// Top-left corner of the viewport.
    TopLeft,
}

/// Primitive JSON attribute value (`string | number | boolean | null`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AttributeValue {
    /// String value.
    String(String),
    /// Signed integer value.
    Integer(i64),
    /// Finite floating-point value.
    Float(f64),
    /// Boolean value.
    Bool(bool),
    /// Explicit JSON `null`.
    Null,
}

impl From<String> for AttributeValue {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<&str> for AttributeValue {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl From<i64> for AttributeValue {
    fn from(value: i64) -> Self {
        Self::Integer(value)
    }
}

impl From<i32> for AttributeValue {
    fn from(value: i32) -> Self {
        Self::Integer(i64::from(value))
    }
}

impl From<u32> for AttributeValue {
    fn from(value: u32) -> Self {
        Self::Integer(i64::from(value))
    }
}

impl From<f64> for AttributeValue {
    fn from(value: f64) -> Self {
        if value.is_finite() {
            Self::Float(value)
        } else {
            Self::Null
        }
    }
}

impl From<f32> for AttributeValue {
    fn from(value: f32) -> Self {
        Self::from(f64::from(value))
    }
}

impl From<bool> for AttributeValue {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

/// 2D bounding rectangle in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoundingBox {
    /// X coordinate of the top-left corner.
    pub x: f64,
    /// Y coordinate of the top-left corner.
    pub y: f64,
    /// Width of the box.
    pub width: f64,
    /// Height of the box.
    pub height: f64,
}

/// Runtime environment metadata attached to a bug report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentInfo {
    /// Runtime platform.
    pub platform: BugPlatform,
    /// Host application semantic version.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_version: Option<String>,
    /// Optional user-agent string.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    /// Operating system name (e.g. `windows`, `linux`, `android`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub os_name: Option<String>,
    /// Operating system version or build identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub os_version: Option<String>,
    /// Locale tag (e.g. `en-US`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    /// IANA timezone identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
    /// Relevant URL if applicable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Logical viewport or window width.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub viewport_width: Option<u32>,
    /// Logical viewport or window height.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub viewport_height: Option<u32>,
    /// Display pixel density scale factor.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_pixel_ratio: Option<f64>,
    /// GPU adapter/renderer name (e.g. from `wgpu::AdapterInfo`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gpu_renderer: Option<String>,
    /// Logical CPU core count.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpu_cores: Option<u32>,
    /// System memory in megabytes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_mb: Option<f64>,
    /// Detected host app capability profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_profile: Option<HostAppProfile>,
}

impl EnvironmentInfo {
    /// Detects basic cross-platform environment fields using the Rust standard library.
    pub fn detect(platform: BugPlatform, app_version: Option<String>) -> Self {
        let cpu_cores = std::thread::available_parallelism()
            .ok()
            .and_then(|count| u32::try_from(count.get()).ok())
            .map(|cores| cores.clamp(1, 1024));

        Self {
            platform,
            app_version,
            user_agent: None,
            os_name: Some(std::env::consts::OS.to_owned()),
            os_version: None,
            locale: None,
            timezone: None,
            url: None,
            viewport_width: None,
            viewport_height: None,
            device_pixel_ratio: None,
            gpu_renderer: None,
            cpu_cores,
            memory_mb: None,
            host_profile: Some(HostAppProfile::for_native_platform(
                platform,
                platform == BugPlatform::Android,
            )),
        }
    }
}

/// Metadata for a single captured object inside a [`CaptureTarget`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapturedObjectDescriptor {
    /// Unique identifier for the captured object.
    pub id: String,
    /// Kind of captured target.
    pub kind: CaptureTargetKind,
    /// Optional human-readable label.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Optional CSS or scene selector.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selector: Option<String>,
    /// Optional element or node tag name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag_name: Option<String>,
    /// Optional bounding box.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounding_box: Option<BoundingBox>,
    /// Additional string key-value attributes.
    #[serde(default)]
    pub attributes: BTreeMap<String, String>,
}

/// Description of the captured UI surface or object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureTarget {
    /// Kind of target captured.
    pub kind: CaptureTargetKind,
    /// Optional bounding box of the captured region.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounding_box: Option<BoundingBox>,
    /// List of specific captured objects (may be empty for full window captures).
    #[serde(default)]
    pub objects: Vec<CapturedObjectDescriptor>,
    /// Optional note describing what was captured.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl CaptureTarget {
    /// Creates a standard `native_window` capture target.
    pub fn native_window(note: Option<String>) -> Self {
        Self {
            kind: CaptureTargetKind::NativeWindow,
            bounding_box: None,
            objects: Vec::new(),
            note,
        }
    }
}

/// Single structured application log entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppLogEntry {
    /// ISO-8601 UTC timestamp string.
    pub timestamp: String,
    /// Log severity level.
    pub level: LogLevel,
    /// Logical source component or module name.
    pub source: String,
    /// Redacted log message body.
    pub message: String,
    /// Optional stack trace or panic backtrace.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stack: Option<String>,
    /// Optional structured primitive attributes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attributes: Option<BTreeMap<String, AttributeValue>>,
}

/// Network request/response log entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkLogEntry {
    /// ISO-8601 UTC timestamp string.
    pub timestamp: String,
    /// HTTP verb (e.g. `GET`, `POST`).
    pub method: String,
    /// Redacted request URL.
    pub url: String,
    /// HTTP status code (`0` if connection failed before receiving a response).
    pub status: u16,
    /// Total duration in milliseconds.
    pub duration_ms: f64,
    /// Optional redacted request headers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_headers: Option<BTreeMap<String, String>>,
    /// Optional redacted response headers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_headers: Option<BTreeMap<String, String>>,
    /// Optional error message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
}

/// Optional WebAssembly module diagnostic entry (for schema parity).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WasmModuleInfo {
    /// Module name.
    pub name: String,
    /// Optional module version.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Linear memory size in bytes.
    pub memory_bytes: u64,
    /// Linear memory page count.
    pub memory_pages: u64,
    /// Optional function table length.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table_length: Option<u64>,
    /// Optional last panic message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_panic_message: Option<String>,
    /// Optional last panic source location.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_panic_location: Option<String>,
}

/// Optional WebAssembly diagnostic summary (for schema parity).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WasmDiagnosticsSummary {
    /// Loaded modules.
    pub modules: Vec<WasmModuleInfo>,
    /// Aggregate memory usage in bytes.
    pub total_memory_bytes: u64,
    /// Observed panic count.
    pub panic_count: u64,
    /// ISO-8601 UTC timestamp of capture.
    pub captured_at: String,
    /// Optional primitive custom state map.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_state: Option<BTreeMap<String, AttributeValue>>,
}

/// Manifest entry declaring an artifact to be uploaded in Step 2 of ingest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactManifestItem {
    /// Client-assigned unique artifact identifier within the bug report.
    pub artifact_id: String,
    /// Category of the artifact.
    pub kind: ArtifactKind,
    /// Sanitized filename without path separators or `..`.
    pub filename: String,
    /// Exact MIME type of the uploaded bytes.
    pub mime_type: ArtifactMimeType,
    /// Exact byte length of the artifact payload.
    pub size_bytes: u64,
    /// Lowercase 64-character hex SHA-256 digest of the payload bytes.
    pub sha256: String,
}

/// Request payload for `POST /api/v1/ingest/bugs`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestBugRequest {
    /// Optional project identifier (server can also infer from ingest key).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    /// Short bug summary (`1..=256` chars).
    pub title: String,
    /// Detailed reproduction steps or context (`0..=32768` chars).
    pub description: String,
    /// Reported severity level (backwards-compatible with legacy servers).
    pub severity: BugSeverity,
    /// Accessible P1–P5 priority level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<BugPriority>,
    /// Source platform.
    pub platform: BugPlatform,
    /// Environment snapshot.
    pub environment: EnvironmentInfo,
    /// Optional target capture descriptor.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capture_target: Option<CaptureTarget>,
    /// Optional WebAssembly diagnostics.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wasm_diagnostics: Option<WasmDiagnosticsSummary>,
    /// Optional inline application logs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_logs: Option<Vec<AppLogEntry>>,
    /// Optional inline network logs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub network_logs: Option<Vec<NetworkLogEntry>>,
    /// Manifest of binary/text artifacts to upload via signed URLs.
    pub artifacts: Vec<ArtifactManifestItem>,
    /// Optional tags (`<= 32` items).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    /// Optional reporter email address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reporter_email: Option<String>,
}

/// Signed URL upload grant returned for a single manifest artifact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactUploadGrant {
    /// Matching artifact identifier from the request manifest.
    pub artifact_id: String,
    /// Signed HTTP PUT URL where the raw artifact bytes must be uploaded.
    pub upload_url: String,
    /// Object storage path assigned by the backend.
    pub gcs_path: String,
    /// ISO-8601 UTC expiration timestamp for the upload URL.
    pub expires_at: String,
}

/// Response payload from `POST /api/v1/ingest/bugs`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestBugResponse {
    /// Server-assigned bug report identifier.
    pub bug_id: String,
    /// Initial bug status.
    pub status: BugStatus,
    /// Signed upload grants for every requested artifact.
    pub upload_grants: Vec<ArtifactUploadGrant>,
    /// ISO-8601 UTC creation timestamp.
    pub created_at: String,
}

/// Request payload for `POST /api/v1/ingest/bugs/:bugId/finalize`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FinalizeBugRequest {
    /// Bug report identifier returned from Step 1.
    pub bug_id: String,
    /// Identifiers of all artifacts successfully uploaded via `PUT`.
    pub uploaded_artifact_ids: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enum_serialization_matches_shared_contract() {
        assert_eq!(serde_json::to_string(&BugPlatform::Web).unwrap(), "\"web\"");
        assert_eq!(
            serde_json::to_string(&BugPlatform::Windows).unwrap(),
            "\"windows\""
        );
        assert_eq!(
            serde_json::to_string(&BugPlatform::Android).unwrap(),
            "\"android\""
        );
        assert_eq!(
            serde_json::to_string(&BugPlatform::Desktop).unwrap(),
            "\"desktop\""
        );

        assert_eq!(
            serde_json::to_string(&BugSeverity::Critical).unwrap(),
            "\"critical\""
        );
        assert_eq!(
            serde_json::to_string(&BugSeverity::High).unwrap(),
            "\"high\""
        );
        assert_eq!(
            serde_json::to_string(&BugSeverity::Medium).unwrap(),
            "\"medium\""
        );
        assert_eq!(serde_json::to_string(&BugSeverity::Low).unwrap(), "\"low\"");

        assert_eq!(serde_json::to_string(&BugStatus::Open).unwrap(), "\"open\"");
        assert_eq!(
            serde_json::to_string(&BugStatus::InProgress).unwrap(),
            "\"in_progress\""
        );
        assert_eq!(
            serde_json::to_string(&BugStatus::WontFix).unwrap(),
            "\"wont_fix\""
        );

        assert_eq!(
            serde_json::to_string(&ArtifactKind::Screenshot).unwrap(),
            "\"screenshot\""
        );
        assert_eq!(
            serde_json::to_string(&ArtifactKind::AppLogs).unwrap(),
            "\"app_logs\""
        );
        assert_eq!(
            serde_json::to_string(&ArtifactKind::MiniDump).unwrap(),
            "\"minidump\""
        );
        assert_eq!(
            serde_json::to_string(&ArtifactKind::Custom).unwrap(),
            "\"custom\""
        );

        assert_eq!(
            serde_json::to_string(&CaptureTargetKind::NativeWindow).unwrap(),
            "\"native_window\""
        );

        assert_eq!(
            serde_json::to_string(&LogLevel::Trace).unwrap(),
            "\"trace\""
        );
        assert_eq!(
            serde_json::to_string(&LogLevel::Debug).unwrap(),
            "\"debug\""
        );
        assert_eq!(serde_json::to_string(&LogLevel::Info).unwrap(), "\"info\"");
        assert_eq!(serde_json::to_string(&LogLevel::Warn).unwrap(), "\"warn\"");
        assert_eq!(
            serde_json::to_string(&LogLevel::Error).unwrap(),
            "\"error\""
        );
        assert_eq!(
            serde_json::to_string(&LogLevel::Fatal).unwrap(),
            "\"fatal\""
        );

        assert_eq!(
            serde_json::to_string(&ArtifactMimeType::Png).unwrap(),
            "\"image/png\""
        );
        assert_eq!(
            serde_json::to_string(&ArtifactMimeType::Json).unwrap(),
            "\"application/json\""
        );
        assert_eq!(
            serde_json::to_string(&ArtifactMimeType::TextPlain).unwrap(),
            "\"text/plain\""
        );
        assert_eq!(
            serde_json::to_string(&ArtifactMimeType::MiniDump).unwrap(),
            "\"application/x-dmp\""
        );
    }

    #[test]
    fn ingest_request_and_finalize_json_field_names_match_camel_case_schema() {
        let req = IngestBugRequest {
            project_id: Some("proj_123".to_owned()),
            title: "Renderer stutter".to_owned(),
            description: "Frame hitch on resize".to_owned(),
            severity: BugSeverity::High,
            priority: Some(BugPriority::P2),
            platform: BugPlatform::Windows,
            environment: EnvironmentInfo {
                platform: BugPlatform::Windows,
                app_version: Some("1.2.3".to_owned()),
                user_agent: None,
                os_name: Some("windows".to_owned()),
                os_version: Some("11".to_owned()),
                locale: None,
                timezone: None,
                url: None,
                viewport_width: Some(1920),
                viewport_height: Some(1080),
                device_pixel_ratio: Some(1.5),
                gpu_renderer: Some("DX12".to_owned()),
                cpu_cores: Some(8),
                memory_mb: Some(16384.0),
                host_profile: Some(HostAppProfile::for_native_platform(
                    BugPlatform::Windows,
                    false,
                )),
            },
            capture_target: Some(CaptureTarget::native_window(Some("main".to_owned()))),
            wasm_diagnostics: None,
            app_logs: Some(vec![AppLogEntry {
                timestamp: "2026-12-23T21:18:17.000Z".to_owned(),
                level: LogLevel::Warn,
                source: "renderer".to_owned(),
                message: "Swapchain recreated".to_owned(),
                stack: None,
                attributes: None,
            }]),
            network_logs: None,
            artifacts: vec![ArtifactManifestItem {
                artifact_id: "art_1".to_owned(),
                kind: ArtifactKind::Screenshot,
                filename: "screenshot.png".to_owned(),
                mime_type: ArtifactMimeType::Png,
                size_bytes: 1234,
                sha256: "a".repeat(64),
            }],
            tags: Some(vec!["wgpu".to_owned()]),
            reporter_email: None,
        };

        let value = serde_json::to_value(&req).unwrap();
        assert_eq!(value["projectId"], "proj_123");
        assert_eq!(value["severity"], "high");
        assert_eq!(value["priority"], "p2");
        assert_eq!(value["platform"], "windows");
        assert_eq!(
            value["environment"]["hostProfile"]["paradigm"],
            "native_windows_egui"
        );
        assert_eq!(value["environment"]["appVersion"], "1.2.3");
        assert_eq!(value["environment"]["viewportWidth"], 1920);
        assert_eq!(value["environment"]["gpuRenderer"], "DX12");
        assert_eq!(value["captureTarget"]["kind"], "native_window");
        assert_eq!(value["appLogs"][0]["level"], "warn");
        assert_eq!(value["artifacts"][0]["artifactId"], "art_1");
        assert_eq!(value["artifacts"][0]["mimeType"], "image/png");
        assert_eq!(value["artifacts"][0]["sizeBytes"], 1234);

        let finalize = FinalizeBugRequest {
            bug_id: "bug_42".to_owned(),
            uploaded_artifact_ids: vec!["art_1".to_owned()],
        };
        let fin_val = serde_json::to_value(&finalize).unwrap();
        assert_eq!(fin_val["bugId"], "bug_42");
        assert_eq!(fin_val["uploadedArtifactIds"][0], "art_1");

        let resp_json = r#"{
            "bugId": "bug_42",
            "status": "open",
            "uploadGrants": [
                {
                    "artifactId": "art_1",
                    "uploadUrl": "http://127.0.0.1:9000/upload/art_1",
                    "gcsPath": "bugs/bug_42/art_1",
                    "expiresAt": "2026-12-23T22:00:00.000Z"
                }
            ],
            "createdAt": "2026-12-23T21:18:17.000Z"
        }"#;
        let parsed: IngestBugResponse = serde_json::from_str(resp_json).unwrap();
        assert_eq!(parsed.bug_id, "bug_42");
        assert_eq!(parsed.status, BugStatus::Open);
        assert_eq!(parsed.upload_grants.len(), 1);
        assert_eq!(parsed.upload_grants[0].artifact_id, "art_1");
    }
}
