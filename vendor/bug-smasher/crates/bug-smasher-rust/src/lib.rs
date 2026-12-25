//! Cross-platform native Rust SDK for Bug Smasher.
//!
//! Designed for zero-WebView native Windows, Linux, macOS, and Android applications.
//! Provides:
//! - Wire types matching `@bug-smasher/shared` 1:1 ([`types`])
//! - Pure-Rust PII and secret redaction ([`redaction`])
//! - Thread-safe bounded log ring buffer, safe log-file tailing, and `MDMP` minidump validation ([`logs`])
//! - RGBA-to-PNG screenshot encoding and optional `wgpu` framebuffer readback ([`capture`])
//! - Non-blocking background uploader implementing the 2-step signed-URL ingest protocol ([`client`])
//! - Optional drop-in `egui` floating trigger pill and capture modal (`egui-widget` feature)

pub mod capture;
pub mod client;
#[cfg(feature = "egui-widget")]
pub mod egui_widget;
pub mod logs;
pub mod redaction;
pub mod types;

#[cfg(feature = "wgpu-capture")]
pub use capture::copy_texture_to_png;
pub use capture::encode_rgba_to_png;
pub use client::{
    BugDraft, BugSmasherClient, BugSmasherConfig, ClientError, DiskAttachmentSelection,
    HttpResponse, INGEST_KEY_HEADER, RawArtifact, SubmitResult, Transport, UploadHandle,
    UploadStatus, UreqTransport, sha256_hex,
};
#[cfg(feature = "egui-widget")]
pub use egui_widget::{
    BugSmasherEguiWidget, BugSmasherWidgetConfig, UploadBannerState, WidgetAction,
};
pub use logs::{
    LogFileError, LogRingBuffer, MINIDUMP_MAGIC, format_utc_timestamp, now_utc_iso8601,
    read_log_file_tail, read_minidump_attachment,
};
pub use redaction::{redact_attributes, redact_log_entry, redact_pii};
pub use types::{
    AppCapability, AppLogEntry, AppParadigm, ArtifactKind, ArtifactManifestItem, ArtifactMimeType,
    ArtifactUploadGrant, AttributeValue, BoundingBox, BugPlatform, BugPriority, BugSeverity,
    BugStatus, CaptureTarget, CaptureTargetKind, CapturedObjectDescriptor, EnvironmentInfo,
    FinalizeBugRequest, HostAppProfile, IngestBugRequest, IngestBugResponse, LogLevel,
    MAX_ARTIFACT_BYTES, MAX_ARTIFACTS_PER_BUG, MAX_BUG_TOTAL_BYTES, NetworkLogEntry,
    WasmDiagnosticsSummary, WasmModuleInfo, WidgetCorner,
};

/// Metadata about the `bug-smasher-rust` SDK crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SdkInfo {
    /// Semantic version of the crate.
    pub version: &'static str,
}

/// Returns metadata about the `bug-smasher-rust` crate.
pub const fn sdk_info() -> SdkInfo {
    SdkInfo {
        version: env!("CARGO_PKG_VERSION"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sdk_info_has_version() {
        let info = sdk_info();
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
    }
}
