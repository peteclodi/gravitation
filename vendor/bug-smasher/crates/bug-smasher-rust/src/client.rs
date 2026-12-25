//! Thread-safe Bug Smasher client implementing the 2-step signed-URL ingest protocol.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::logs::{
    LogFileError, LogRingBuffer, read_log_file_tail, read_minidump_attachment, truncate_chars,
};
use crate::redaction::{redact_attributes, redact_pii};
use crate::types::{
    AppLogEntry, ArtifactKind, ArtifactManifestItem, ArtifactMimeType, AttributeValue, BugPlatform,
    BugPriority, BugSeverity, BugStatus, CaptureTarget, EnvironmentInfo, FinalizeBugRequest,
    HostAppProfile, IngestBugRequest, IngestBugResponse, LogLevel, MAX_ARTIFACT_BYTES,
    MAX_ARTIFACTS_PER_BUG, MAX_BUG_TOTAL_BYTES,
};

/// HTTP header name carrying the project ingest key.
pub const INGEST_KEY_HEADER: &str = "X-Bug-Smasher-Key";

/// Configuration for [`BugSmasherClient`].
#[derive(Clone)]
pub struct BugSmasherConfig {
    /// Base URL of the Bug Smasher API (e.g. `https://api.bugsmasher.dev` or `http://127.0.0.1:8080`).
    pub endpoint: String,
    /// Project ingest API key sent in the `X-Bug-Smasher-Key` header.
    pub ingest_key: String,
    /// Optional explicit project ID.
    pub project_id: Option<String>,
    /// Host application version string (e.g. `1.4.2`).
    pub app_version: Option<String>,
    /// Optional Git commit SHA tagged onto submitted reports.
    pub commit_sha: Option<String>,
    /// Runtime platform reported in bug payloads.
    pub platform: BugPlatform,
    /// Maximum number of log entries kept in the bounded ring buffer.
    pub max_log_entries: usize,
    /// Tags automatically attached to every submitted report.
    pub default_tags: Vec<String>,
    /// HTTP request timeout in seconds.
    pub timeout_secs: u64,
}

impl BugSmasherConfig {
    /// Creates a new configuration with sensible cross-platform defaults.
    pub fn new(endpoint: impl Into<String>, ingest_key: impl Into<String>) -> Self {
        Self {
            endpoint: endpoint.into(),
            ingest_key: ingest_key.into(),
            project_id: None,
            app_version: None,
            commit_sha: None,
            platform: BugPlatform::current(),
            max_log_entries: 500,
            default_tags: Vec::new(),
            timeout_secs: 15,
        }
    }
}

impl fmt::Debug for BugSmasherConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BugSmasherConfig")
            .field("endpoint", &self.endpoint)
            .field("ingest_key", &"[REDACTED]")
            .field("project_id", &self.project_id)
            .field("app_version", &self.app_version)
            .field("commit_sha", &self.commit_sha)
            .field("platform", &self.platform)
            .field("max_log_entries", &self.max_log_entries)
            .field("default_tags", &self.default_tags)
            .field("timeout_secs", &self.timeout_secs)
            .finish()
    }
}

/// Binary or text artifact staged for upload during Step 2 of ingest.
#[derive(Debug, Clone)]
pub struct RawArtifact {
    /// Client-assigned unique artifact identifier within the bug report.
    pub artifact_id: String,
    /// Semantic kind of the artifact.
    pub kind: ArtifactKind,
    /// Filename (sanitized to disallow path traversal before submission).
    pub filename: String,
    /// Exact MIME type sent in the manifest and `PUT` `Content-Type` header.
    pub mime_type: ArtifactMimeType,
    /// Raw artifact payload bytes.
    pub bytes: Vec<u8>,
}

/// Selection of previously attached disk files to include with a [`BugDraft`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskAttachmentSelection {
    /// Include all attached log files and minidumps.
    All,
    /// Include only attached log files.
    LogFilesOnly,
    /// Include only attached minidumps.
    MinidumpsOnly,
    /// Do not include attached disk files.
    None,
}

impl DiskAttachmentSelection {
    /// Builds a selection from two booleans.
    pub const fn from_flags(include_log_files: bool, include_minidumps: bool) -> Self {
        match (include_log_files, include_minidumps) {
            (true, true) => Self::All,
            (true, false) => Self::LogFilesOnly,
            (false, true) => Self::MinidumpsOnly,
            (false, false) => Self::None,
        }
    }

    const fn includes_log_files(self) -> bool {
        matches!(self, Self::All | Self::LogFilesOnly)
    }

    const fn includes_minidumps(self) -> bool {
        matches!(self, Self::All | Self::MinidumpsOnly)
    }
}

/// User-authored bug report draft passed to [`BugSmasherClient::submit_sync`] or [`BugSmasherClient::submit_async`].
#[derive(Debug, Clone)]
pub struct BugDraft {
    /// Concise bug title (`1..=256` characters).
    pub title: String,
    /// Detailed description or reproduction steps (`0..=32768` characters).
    pub description: String,
    /// Bug severity.
    pub severity: BugSeverity,
    /// Optional P1–P5 priority (derived from `severity` when omitted).
    pub priority: Option<BugPriority>,
    /// Additional tags merged with `default_tags`.
    pub tags: Vec<String>,
    /// Optional reporter email address.
    pub reporter_email: Option<String>,
    /// Optional target capture metadata.
    pub capture_target: Option<CaptureTarget>,
    /// Optional PNG screenshot bytes.
    pub screenshot_png: Option<Vec<u8>>,
    /// Whether to include buffered application logs (`appLogs` + `app-logs.json` artifact).
    pub include_logs: bool,
    /// Whether to include `custom-state.json` when custom state is present.
    pub include_custom_state: bool,
    /// Which pre-attached disk files (log files / minidumps) to include.
    pub disk_attachments: DiskAttachmentSelection,
    /// Any additional caller-supplied artifacts.
    pub extra_artifacts: Vec<RawArtifact>,
}

impl BugDraft {
    /// Creates a new draft with default medium severity and all diagnostics enabled.
    pub fn new(title: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            description: description.into(),
            severity: BugSeverity::Medium,
            priority: None,
            tags: Vec::new(),
            reporter_email: None,
            capture_target: Some(CaptureTarget::native_window(None)),
            screenshot_png: None,
            include_logs: true,
            include_custom_state: true,
            disk_attachments: DiskAttachmentSelection::All,
            extra_artifacts: Vec::new(),
        }
    }
}

/// Successful outcome of the 2-step ingest and finalize workflow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubmitResult {
    /// Server-assigned bug identifier.
    pub bug_id: String,
    /// Server-assigned initial status.
    pub status: BugStatus,
    /// Artifact IDs uploaded and finalized.
    pub uploaded_artifact_ids: Vec<String>,
    /// Server-assigned RFC 3339 creation timestamp.
    pub created_at: String,
}

/// Errors produced by [`BugSmasherClient`].
#[derive(Debug)]
pub enum ClientError {
    /// Invalid configuration (e.g., empty endpoint or ingest key).
    InvalidConfig(String),
    /// Client-side payload validation failure before sending network requests.
    Validation(String),
    /// JSON serialization or deserialization failure.
    Serialization(String),
    /// Underlying HTTP transport error (connection refused, DNS failure, timeout).
    Transport(String),
    /// Non-2xx HTTP response returned by the ingest API or signed upload target.
    HttpStatus {
        /// HTTP status code.
        status: u16,
        /// Response body snippet.
        body: String,
    },
    /// Backend did not return an upload grant for one of the requested artifacts.
    MissingUploadGrant {
        /// Artifact ID missing from `uploadGrants`.
        artifact_id: String,
    },
    /// Error reading a local log file or minidump attachment.
    LogFile(LogFileError),
}

impl fmt::Display for ClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "invalid BugSmasherConfig: {msg}"),
            Self::Validation(msg) => write!(f, "bug report validation failed: {msg}"),
            Self::Serialization(msg) => write!(f, "JSON serialization error: {msg}"),
            Self::Transport(msg) => write!(f, "HTTP transport error: {msg}"),
            Self::HttpStatus { status, body } => {
                if body.is_empty() {
                    write!(f, "HTTP request failed with status {status}")
                } else {
                    write!(f, "HTTP request failed with status {status}: {body}")
                }
            }
            Self::MissingUploadGrant { artifact_id } => {
                write!(
                    f,
                    "server omitted upload grant for artifact '{artifact_id}'"
                )
            }
            Self::LogFile(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for ClientError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::LogFile(err) => Some(err),
            _ => None,
        }
    }
}

impl From<LogFileError> for ClientError {
    fn from(value: LogFileError) -> Self {
        Self::LogFile(value)
    }
}

/// Minimal HTTP response returned by [`Transport`].
#[derive(Debug, Clone)]
pub struct HttpResponse {
    /// HTTP status code.
    pub status: u16,
    /// Response body UTF-8 text.
    pub body: String,
}

/// Pluggable HTTP transport abstraction.
///
/// Desktop platforms use [`UreqTransport`] with rustls HTTPS by default.
/// Android builds can either use [`UreqTransport`] over local HTTP or inject a
/// custom JNI/OkHttp HTTPS implementation via [`BugSmasherClient::with_transport`].
pub trait Transport: Send + Sync + fmt::Debug {
    /// Sends an authenticated JSON `POST` request with `X-Bug-Smasher-Key`.
    fn post_json(
        &self,
        url: &str,
        ingest_key: &str,
        body: &[u8],
    ) -> Result<HttpResponse, ClientError>;

    /// Sends a raw binary `PUT` request to a signed upload URL with exact `Content-Type`.
    fn put_bytes(
        &self,
        url: &str,
        content_type: &str,
        body: &[u8],
    ) -> Result<HttpResponse, ClientError>;
}

/// Default synchronous HTTP transport backed by `ureq`.
pub struct UreqTransport {
    agent: ureq::Agent,
}

impl fmt::Debug for UreqTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UreqTransport").finish_non_exhaustive()
    }
}

impl UreqTransport {
    /// Creates a new `ureq` transport configured with the given request timeout.
    pub fn new(timeout: Duration) -> Self {
        let agent = ureq::AgentBuilder::new().timeout(timeout).build();
        Self { agent }
    }
}

impl Transport for UreqTransport {
    fn post_json(
        &self,
        url: &str,
        ingest_key: &str,
        body: &[u8],
    ) -> Result<HttpResponse, ClientError> {
        let result = self
            .agent
            .post(url)
            .set("Content-Type", "application/json")
            .set(INGEST_KEY_HEADER, ingest_key)
            .send_bytes(body);
        map_ureq_result(result)
    }

    fn put_bytes(
        &self,
        url: &str,
        content_type: &str,
        body: &[u8],
    ) -> Result<HttpResponse, ClientError> {
        let result = self
            .agent
            .put(url)
            .set("Content-Type", content_type)
            .send_bytes(body);
        map_ureq_result(result)
    }
}

fn map_ureq_result(
    result: Result<ureq::Response, ureq::Error>,
) -> Result<HttpResponse, ClientError> {
    match result {
        Ok(resp) => {
            let status = resp.status();
            let body = resp.into_string().unwrap_or_default();
            Ok(HttpResponse { status, body })
        }
        Err(ureq::Error::Status(status, resp)) => {
            let body = resp.into_string().unwrap_or_default();
            Err(ClientError::HttpStatus { status, body })
        }
        Err(ureq::Error::Transport(err)) => Err(ClientError::Transport(err.to_string())),
    }
}

/// Non-blocking poll status for an asynchronous background upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UploadStatus {
    /// Background upload thread is still running.
    InProgress,
    /// Upload completed and was finalized on the server.
    Succeeded(SubmitResult),
    /// Upload failed with an error message.
    Failed(String),
}

/// Non-blocking handle returned by [`BugSmasherClient::submit_async`].
///
/// Designed to be polled once per frame inside a 60/120 FPS render loop without blocking.
pub struct UploadHandle {
    rx: Receiver<Result<SubmitResult, ClientError>>,
    cached: Option<UploadStatus>,
}

impl fmt::Debug for UploadHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UploadHandle")
            .field("cached", &self.cached)
            .finish_non_exhaustive()
    }
}

impl UploadHandle {
    /// Polls the background upload without blocking the calling thread.
    pub fn poll(&mut self) -> UploadStatus {
        if let Some(done) = &self.cached {
            return done.clone();
        }
        match self.rx.try_recv() {
            Ok(Ok(res)) => {
                let status = UploadStatus::Succeeded(res);
                self.cached = Some(status.clone());
                status
            }
            Ok(Err(err)) => {
                let status = UploadStatus::Failed(err.to_string());
                self.cached = Some(status.clone());
                status
            }
            Err(TryRecvError::Empty) => UploadStatus::InProgress,
            Err(TryRecvError::Disconnected) => {
                let status = UploadStatus::Failed(
                    "background upload thread terminated unexpectedly".to_owned(),
                );
                self.cached = Some(status.clone());
                status
            }
        }
    }

    /// Returns `true` once the upload has either succeeded or failed.
    pub fn is_finished(&mut self) -> bool {
        !matches!(self.poll(), UploadStatus::InProgress)
    }

    /// Blocks until the background upload finishes (intended for tests or shutdown hooks).
    pub fn wait(self) -> Result<SubmitResult, ClientError> {
        if let Some(status) = self.cached {
            return match status {
                UploadStatus::Succeeded(res) => Ok(res),
                UploadStatus::Failed(msg) => Err(ClientError::Transport(msg)),
                UploadStatus::InProgress => unreachable!(),
            };
        }
        self.rx.recv().map_err(|_| {
            ClientError::Transport("background upload thread terminated unexpectedly".to_owned())
        })?
    }
}

#[derive(Debug)]
struct ClientInner {
    config: BugSmasherConfig,
    logs: LogRingBuffer,
    environment: Mutex<EnvironmentInfo>,
    custom_state: Mutex<BTreeMap<String, AttributeValue>>,
    attached_log_files: Mutex<Vec<RawArtifact>>,
    attached_minidumps: Mutex<Vec<RawArtifact>>,
    transport: Arc<dyn Transport>,
}

/// Thread-safe, cheaply cloneable native Bug Smasher SDK client.
#[derive(Debug, Clone)]
pub struct BugSmasherClient {
    inner: Arc<ClientInner>,
}

impl BugSmasherClient {
    /// Creates a new client using the default [`UreqTransport`].
    pub fn new(config: BugSmasherConfig) -> Result<Self, ClientError> {
        let timeout = Duration::from_secs(config.timeout_secs.max(1));
        let transport: Arc<dyn Transport> = Arc::new(UreqTransport::new(timeout));
        Self::with_transport(config, transport)
    }

    /// Creates a new client with a custom [`Transport`] implementation.
    pub fn with_transport(
        mut config: BugSmasherConfig,
        transport: Arc<dyn Transport>,
    ) -> Result<Self, ClientError> {
        let normalized_endpoint = config.endpoint.trim().trim_end_matches('/').to_owned();
        config.endpoint = normalized_endpoint;
        if config.endpoint.is_empty() {
            return Err(ClientError::InvalidConfig(
                "endpoint URL must not be empty".to_owned(),
            ));
        }
        if !config.endpoint.starts_with("http://") && !config.endpoint.starts_with("https://") {
            return Err(ClientError::InvalidConfig(
                "endpoint URL must start with http:// or https://".to_owned(),
            ));
        }
        if config.ingest_key.trim().is_empty() {
            return Err(ClientError::InvalidConfig(
                "ingest_key must not be empty".to_owned(),
            ));
        }

        let env = EnvironmentInfo::detect(config.platform, config.app_version.clone());
        let logs = LogRingBuffer::new(config.max_log_entries);

        Ok(Self {
            inner: Arc::new(ClientInner {
                config,
                logs,
                environment: Mutex::new(env),
                custom_state: Mutex::new(BTreeMap::new()),
                attached_log_files: Mutex::new(Vec::new()),
                attached_minidumps: Mutex::new(Vec::new()),
                transport,
            }),
        })
    }

    /// Appends a timestamped log message to the bounded ring buffer (PII-redacted).
    pub fn log(&self, level: LogLevel, source: impl Into<String>, message: impl Into<String>) {
        self.inner.logs.log(level, source, message);
    }

    /// Appends a pre-built structured [`AppLogEntry`] to the ring buffer (PII-redacted).
    pub fn log_entry(&self, entry: AppLogEntry) {
        self.inner.logs.push(entry);
    }

    /// Records a panic as a `LogLevel::Fatal` log entry with optional source location and backtrace.
    pub fn record_panic(
        &self,
        message: impl Into<String>,
        location: Option<String>,
        backtrace: Option<String>,
    ) {
        let mut attrs = BTreeMap::new();
        if let Some(loc) = location {
            attrs.insert("location".to_owned(), AttributeValue::from(loc));
        }
        let attrs_opt = if attrs.is_empty() { None } else { Some(attrs) };
        self.inner
            .logs
            .log_with_details(LogLevel::Fatal, "panic", message, backtrace, attrs_opt);
    }

    /// Reads the tail of a UTF-8 log file (up to `max_bytes`), redacts PII, and stages it as an attachment.
    ///
    /// Returns the number of sanitized bytes staged.
    pub fn attach_log_file(&self, path: &Path, max_bytes: usize) -> Result<usize, ClientError> {
        let tail = read_log_file_tail(path, max_bytes)?;
        let bytes = tail.into_bytes();
        let len = bytes.len();
        if len == 0 {
            return Err(ClientError::Validation(
                "log file tail is empty and cannot be uploaded as a 0-byte artifact".to_owned(),
            ));
        }
        let filename = sanitize_filename(
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("app-tail.log"),
            "app-tail.log",
        );

        let mut guard = self
            .inner
            .attached_log_files
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let idx = guard.len() + 1;
        guard.push(RawArtifact {
            artifact_id: format!("log_file_{idx}"),
            kind: ArtifactKind::AppLogs,
            filename,
            mime_type: ArtifactMimeType::TextPlain,
            bytes,
        });
        Ok(len)
    }

    /// Reads a crash minidump from disk, verifies its `MDMP` magic header, and stages it for upload.
    ///
    /// Returns the number of bytes staged.
    pub fn attach_minidump(&self, path: &Path, max_bytes: usize) -> Result<usize, ClientError> {
        let bytes = read_minidump_attachment(path, max_bytes)?;
        let len = bytes.len();
        let filename = sanitize_filename(
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("crash.dmp"),
            "crash.dmp",
        );

        let mut guard = self
            .inner
            .attached_minidumps
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let idx = guard.len() + 1;
        guard.push(RawArtifact {
            artifact_id: format!("minidump_{idx}"),
            kind: ArtifactKind::MiniDump,
            filename,
            mime_type: ArtifactMimeType::MiniDump,
            bytes,
        });
        Ok(len)
    }

    /// Returns the configured [`BugPlatform`] for this client.
    pub fn platform(&self) -> BugPlatform {
        self.inner.config.platform
    }

    /// Returns the detected [`HostAppProfile`] describing native capture capabilities.
    pub fn host_profile(&self) -> HostAppProfile {
        HostAppProfile::for_native_platform(
            self.inner.config.platform,
            self.inner.config.platform == BugPlatform::Android,
        )
    }

    /// Replaces the environment metadata snapshot sent with future reports.
    pub fn set_environment(&self, environment: EnvironmentInfo) {
        let mut guard = self
            .inner
            .environment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *guard = environment;
    }

    /// Mutates the stored [`EnvironmentInfo`] in place (e.g., to set GPU renderer or viewport size).
    pub fn update_environment(&self, updater: impl FnOnce(&mut EnvironmentInfo)) {
        let mut guard = self
            .inner
            .environment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        updater(&mut guard);
    }

    /// Sets or updates a custom key-value diagnostic state entry.
    pub fn set_custom_state(&self, key: impl Into<String>, value: impl Into<AttributeValue>) {
        let mut guard = self
            .inner
            .custom_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.insert(key.into(), value.into());
    }

    /// Removes a key from the custom diagnostic state map.
    pub fn remove_custom_state(&self, key: &str) {
        let mut guard = self
            .inner
            .custom_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.remove(key);
    }

    /// Returns a redacted snapshot of custom diagnostic state.
    pub fn custom_state_snapshot(&self) -> BTreeMap<String, AttributeValue> {
        let guard = self
            .inner
            .custom_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        redact_attributes(&guard)
    }

    /// Returns a chronological snapshot of buffered log entries.
    pub fn logs_snapshot(&self) -> Vec<AppLogEntry> {
        self.inner.logs.snapshot()
    }

    /// Returns the number of buffered log entries.
    pub fn log_count(&self) -> usize {
        self.inner.logs.len()
    }

    /// Returns the number of custom state keys currently stored.
    pub fn custom_state_count(&self) -> usize {
        self.inner
            .custom_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .len()
    }

    /// Returns the number of staged log file attachments.
    pub fn attached_log_file_count(&self) -> usize {
        self.inner
            .attached_log_files
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .len()
    }

    /// Returns the number of staged minidump attachments.
    pub fn attached_minidump_count(&self) -> usize {
        self.inner
            .attached_minidumps
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .len()
    }

    /// Clears all staged log file and minidump attachments.
    pub fn clear_attachments(&self) {
        self.inner
            .attached_log_files
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
        self.inner
            .attached_minidumps
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
    }

    /// Executes the full 2-step ingest protocol synchronously on the current thread:
    /// 1. `POST {endpoint}/api/v1/ingest/bugs` with manifest + SHA-256 hashes
    /// 2. `PUT <uploadUrl>` for every artifact with exact `Content-Type`
    /// 3. `POST {endpoint}/api/v1/ingest/bugs/{bugId}/finalize`
    pub fn submit_sync(&self, draft: BugDraft) -> Result<SubmitResult, ClientError> {
        let (request, raw_artifacts) = self.build_ingest_payload(draft)?;

        // Step 1: POST /api/v1/ingest/bugs
        let ingest_url = format!("{}/api/v1/ingest/bugs", self.inner.config.endpoint);
        let ingest_body = serde_json::to_vec(&request)
            .map_err(|err| ClientError::Serialization(err.to_string()))?;
        let ingest_resp = self.inner.transport.post_json(
            &ingest_url,
            &self.inner.config.ingest_key,
            &ingest_body,
        )?;
        ensure_success_status(&ingest_resp)?;

        let parsed: IngestBugResponse = serde_json::from_str(&ingest_resp.body)
            .map_err(|err| ClientError::Serialization(err.to_string()))?;

        // Step 2: PUT each artifact to its signed upload URL
        let mut uploaded_artifact_ids = Vec::with_capacity(raw_artifacts.len());
        for artifact in &raw_artifacts {
            let grant = parsed
                .upload_grants
                .iter()
                .find(|g| g.artifact_id == artifact.artifact_id)
                .ok_or_else(|| ClientError::MissingUploadGrant {
                    artifact_id: artifact.artifact_id.clone(),
                })?;

            let put_resp = self.inner.transport.put_bytes(
                &grant.upload_url,
                artifact.mime_type.as_str(),
                &artifact.bytes,
            )?;
            ensure_success_status(&put_resp)?;
            uploaded_artifact_ids.push(artifact.artifact_id.clone());
        }

        // Step 3: POST /api/v1/ingest/bugs/:bugId/finalize
        let finalize_url = format!(
            "{}/api/v1/ingest/bugs/{}/finalize",
            self.inner.config.endpoint, parsed.bug_id
        );
        let finalize_req = FinalizeBugRequest {
            bug_id: parsed.bug_id.clone(),
            uploaded_artifact_ids: uploaded_artifact_ids.clone(),
        };
        let finalize_body = serde_json::to_vec(&finalize_req)
            .map_err(|err| ClientError::Serialization(err.to_string()))?;
        let finalize_resp = self.inner.transport.post_json(
            &finalize_url,
            &self.inner.config.ingest_key,
            &finalize_body,
        )?;
        ensure_success_status(&finalize_resp)?;

        Ok(SubmitResult {
            bug_id: parsed.bug_id,
            status: parsed.status,
            uploaded_artifact_ids,
            created_at: parsed.created_at,
        })
    }

    /// Spawns a background thread to submit the bug report without blocking the render loop.
    pub fn submit_async(&self, draft: BugDraft) -> UploadHandle {
        let client = self.clone();
        let (tx, rx) = mpsc::channel();
        let spawn_res = thread::Builder::new()
            .name("bug-smasher-upload".to_owned())
            .spawn(move || {
                let res = client.submit_sync(draft);
                let _ = tx.send(res);
            });

        if let Err(err) = spawn_res {
            let (err_tx, err_rx) = mpsc::channel();
            let _ = err_tx.send(Err(ClientError::Transport(format!(
                "failed to spawn upload thread: {err}"
            ))));
            return UploadHandle {
                rx: err_rx,
                cached: None,
            };
        }

        UploadHandle { rx, cached: None }
    }

    fn build_ingest_payload(
        &self,
        draft: BugDraft,
    ) -> Result<(IngestBugRequest, Vec<RawArtifact>), ClientError> {
        let title = truncate_chars(redact_pii(draft.title.trim()).trim(), 256);
        if title.is_empty() {
            return Err(ClientError::Validation(
                "bug report title must not be empty".to_owned(),
            ));
        }
        let description = truncate_chars(&redact_pii(&draft.description), 32_768);

        let mut environment = self
            .inner
            .environment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        if environment.host_profile.is_none() {
            environment.host_profile = Some(self.host_profile());
        }

        let priority = draft
            .priority
            .unwrap_or_else(|| BugPriority::from_severity(draft.severity));
        let severity = if draft.priority.is_some() {
            priority.to_severity()
        } else {
            draft.severity
        };

        let (app_logs, raw_artifacts) = self.collect_artifacts_and_logs(
            draft.screenshot_png,
            draft.include_logs,
            draft.include_custom_state,
            draft.disk_attachments,
            draft.extra_artifacts,
        )?;
        let manifest = build_artifact_manifest(&raw_artifacts)?;
        let tags = self.collect_tags(&draft.tags);

        let req = IngestBugRequest {
            project_id: self.inner.config.project_id.clone(),
            title,
            description,
            severity,
            priority: Some(priority),
            platform: self.inner.config.platform,
            environment,
            capture_target: draft.capture_target,
            wasm_diagnostics: None,
            app_logs,
            network_logs: None,
            artifacts: manifest,
            tags,
            reporter_email: draft.reporter_email,
        };

        Ok((req, raw_artifacts))
    }

    fn collect_artifacts_and_logs(
        &self,
        screenshot_png: Option<Vec<u8>>,
        include_logs: bool,
        include_custom_state: bool,
        disk_attachments: DiskAttachmentSelection,
        extra_artifacts: Vec<RawArtifact>,
    ) -> Result<(Option<Vec<AppLogEntry>>, Vec<RawArtifact>), ClientError> {
        let mut raw_artifacts = Vec::new();

        if let Some(png_bytes) = screenshot_png
            && !png_bytes.is_empty()
        {
            raw_artifacts.push(RawArtifact {
                artifact_id: "screenshot".to_owned(),
                kind: ArtifactKind::Screenshot,
                filename: "screenshot.png".to_owned(),
                mime_type: ArtifactMimeType::Png,
                bytes: png_bytes,
            });
        }

        let app_logs = if include_logs {
            let snapshot = self.logs_snapshot();
            if snapshot.is_empty() {
                None
            } else {
                let json_bytes = serde_json::to_vec_pretty(&snapshot)
                    .map_err(|err| ClientError::Serialization(err.to_string()))?;
                raw_artifacts.push(RawArtifact {
                    artifact_id: "app_logs".to_owned(),
                    kind: ArtifactKind::AppLogs,
                    filename: "app-logs.json".to_owned(),
                    mime_type: ArtifactMimeType::Json,
                    bytes: json_bytes,
                });
                Some(snapshot)
            }
        } else {
            None
        };

        if include_custom_state {
            let state = self.custom_state_snapshot();
            if !state.is_empty() {
                let json_bytes = serde_json::to_vec_pretty(&state)
                    .map_err(|err| ClientError::Serialization(err.to_string()))?;
                raw_artifacts.push(RawArtifact {
                    artifact_id: "custom_state".to_owned(),
                    kind: ArtifactKind::Custom,
                    filename: "custom-state.json".to_owned(),
                    mime_type: ArtifactMimeType::Json,
                    bytes: json_bytes,
                });
            }
        }

        if disk_attachments.includes_log_files() {
            let log_files = self
                .inner
                .attached_log_files
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone();
            raw_artifacts.extend(log_files);
        }

        if disk_attachments.includes_minidumps() {
            let dumps = self
                .inner
                .attached_minidumps
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone();
            raw_artifacts.extend(dumps);
        }

        for mut extra in extra_artifacts {
            if extra.bytes.is_empty() {
                continue;
            }
            extra.filename = sanitize_filename(&extra.filename, "artifact.bin");
            raw_artifacts.push(extra);
        }

        Ok((app_logs, raw_artifacts))
    }

    fn collect_tags(&self, draft_tags: &[String]) -> Option<Vec<String>> {
        let mut out = Vec::new();
        for tag in self
            .inner
            .config
            .default_tags
            .iter()
            .chain(draft_tags.iter())
        {
            let clean = truncate_chars(tag.trim(), 64);
            if !clean.is_empty() && !out.contains(&clean) && out.len() < 32 {
                out.push(clean);
            }
        }
        if let Some(sha) = &self.inner.config.commit_sha {
            let clean_sha = sha.trim();
            if !clean_sha.is_empty() && out.len() < 32 {
                let tag = truncate_chars(&format!("commit:{clean_sha}"), 64);
                if !out.contains(&tag) {
                    out.push(tag);
                }
            }
        }
        if out.is_empty() { None } else { Some(out) }
    }
}

fn build_artifact_manifest(
    raw_artifacts: &[RawArtifact],
) -> Result<Vec<ArtifactManifestItem>, ClientError> {
    if raw_artifacts.len() > MAX_ARTIFACTS_PER_BUG {
        return Err(ClientError::Validation(format!(
            "artifact count ({}) exceeds maximum ({MAX_ARTIFACTS_PER_BUG})",
            raw_artifacts.len()
        )));
    }

    let mut total_bytes: usize = 0;
    let mut manifest = Vec::with_capacity(raw_artifacts.len());
    for artifact in raw_artifacts {
        let size = artifact.bytes.len();
        if size == 0 {
            return Err(ClientError::Validation(format!(
                "artifact '{}' is empty",
                artifact.artifact_id
            )));
        }
        if size > MAX_ARTIFACT_BYTES {
            return Err(ClientError::Validation(format!(
                "artifact '{}' ({size} bytes) exceeds maximum ({MAX_ARTIFACT_BYTES} bytes)",
                artifact.artifact_id
            )));
        }
        total_bytes = total_bytes.saturating_add(size);
        if total_bytes > MAX_BUG_TOTAL_BYTES {
            return Err(ClientError::Validation(format!(
                "total artifact bytes ({total_bytes}) exceeds maximum ({MAX_BUG_TOTAL_BYTES} bytes)"
            )));
        }
        manifest.push(ArtifactManifestItem {
            artifact_id: artifact.artifact_id.clone(),
            kind: artifact.kind,
            filename: artifact.filename.clone(),
            mime_type: artifact.mime_type,
            size_bytes: u64::try_from(size).unwrap_or(u64::MAX),
            sha256: sha256_hex(&artifact.bytes),
        });
    }
    Ok(manifest)
}

fn ensure_success_status(resp: &HttpResponse) -> Result<(), ClientError> {
    if (200..300).contains(&resp.status) {
        Ok(())
    } else {
        Err(ClientError::HttpStatus {
            status: resp.status,
            body: resp.body.clone(),
        })
    }
}

/// Computes a lowercase 64-character hexadecimal SHA-256 digest.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

fn sanitize_filename(raw: &str, fallback: &str) -> String {
    let stripped = raw.replace("..", "_").replace(['/', '\\', '\0'], "_");
    let trimmed = stripped.trim();
    if trimmed.is_empty() {
        fallback.to_owned()
    } else {
        truncate_chars(trimmed, 255)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_debug_redacts_ingest_key() {
        let cfg = BugSmasherConfig::new("http://127.0.0.1:8080", "bsk_super_secret_key");
        let debug_str = format!("{cfg:?}");
        assert!(!debug_str.contains("bsk_super_secret_key"));
        assert!(debug_str.contains("[REDACTED]"));
    }

    #[test]
    fn rejects_invalid_config() {
        assert!(BugSmasherClient::new(BugSmasherConfig::new("", "key")).is_err());
        assert!(BugSmasherClient::new(BugSmasherConfig::new("ftp://host", "key")).is_err());
        assert!(
            BugSmasherClient::new(BugSmasherConfig::new("https://api.example.com", "  ")).is_err()
        );
    }

    #[test]
    fn sha256_hex_matches_known_vector() {
        assert_eq!(
            sha256_hex(b"hello"),
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }

    #[test]
    fn sanitize_filename_blocks_traversal() {
        assert_eq!(
            sanitize_filename("../../etc/passwd", "x.log"),
            "____etc_passwd"
        );
        assert_eq!(sanitize_filename("", "fallback.log"), "fallback.log");
    }

    #[test]
    fn record_panic_pushes_redacted_fatal_entry() {
        let client =
            BugSmasherClient::new(BugSmasherConfig::new("http://127.0.0.1:1", "k")).unwrap();
        client.record_panic(
            "panic with Bearer secret123",
            Some("src/sim.rs:42".to_owned()),
            Some("frame 0: alice@example.com".to_owned()),
        );
        let logs = client.logs_snapshot();
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].level, LogLevel::Fatal);
        assert_eq!(logs[0].source, "panic");
        assert_eq!(logs[0].message, "panic with Bearer [REDACTED]");
        assert_eq!(logs[0].stack.as_deref(), Some("frame 0: [REDACTED]"));
    }
}
