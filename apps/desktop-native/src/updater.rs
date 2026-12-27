//! Secure, non-blocking cloud auto-updater ("auto-cabbing") for native desktop builds.
//!
//! Security invariants:
//! - Manifest fetched strictly over HTTPS from [`CLOUD_MANIFEST_URL`].
//! - Download URLs and every redirect hop are validated against [`ALLOWED_DOWNLOAD_HOSTS`].
//! - File size capped at [`MAX_UPDATE_BYTES`].
//! - Exact lowercase 64-hex SHA-256 verification required before applying any binary or MSI.
//! - Failed or mismatched staging files are deleted immediately (fail closed).

use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};

use gravitation_hud::UpdatePhase;
use serde::Deserialize;
use sha2::{Digest, Sha256};

#[cfg(not(target_os = "android"))]
use std::io::Write;
#[cfg(not(target_os = "android"))]
use std::sync::mpsc::Sender;
#[cfg(not(target_os = "android"))]
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::diag::WindowsUpdateHelperMode;

/// Embedded build version (set by `build.rs` in CI to `2.0.<commit_count>`).
pub const BUILD_APP_VERSION: &str = env!("GRAVITATION_APP_VERSION");
/// Embedded commit SHA (set by `build.rs` in CI to `$GITHUB_SHA`).
pub const BUILD_COMMIT_SHA: &str = env!("GRAVITATION_BUILD_SHA");
/// Embedded CI run ID (set by `build.rs` in CI to `$GITHUB_RUN_ID`).
pub const BUILD_RUN_ID: &str = env!("GRAVITATION_RUN_ID");
/// Embedded UTC build timestamp (set by `build.rs` in CI).
pub const BUILD_BUILT_AT: &str = env!("GRAVITATION_BUILT_AT");

/// Hardcoded HTTPS release manifest endpoint on Firebase Hosting.
pub const CLOUD_MANIFEST_URL: &str = "https://gravitation-8f550-downloads.web.app/manifest.json";
/// Hardcoded HTTPS download origin allow-list for public native installers.
pub const ALLOWED_DOWNLOAD_PREFIX: &str =
    "https://github.com/peteclodi/gravitation-releases/releases/download/";
/// Exact allow-listed hosts permitted during release asset downloads & redirects.
pub const ALLOWED_DOWNLOAD_HOSTS: [&str; 4] = [
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "github-releases.githubusercontent.com",
];
/// Public web downloads page URL (used as fallback on non-Windows platforms).
pub const WEB_DOWNLOADS_PAGE_URL: &str = "https://gravitation-8f550.web.app/downloads";
/// Hard upper bound for any downloaded installer or executable (150 MiB).
pub const MAX_UPDATE_BYTES: u64 = 150 * 1024 * 1024;
/// Maximum manifest response size (256 KiB).
pub const MAX_MANIFEST_BYTES: usize = 256 * 1024;
/// Maximum number of HTTP redirects followed during download.
pub const MAX_REDIRECT_HOPS: usize = 5;
/// Filename used to persist detached Windows updater failures for the next launch.
pub const LAST_UPDATE_ERROR_FILE: &str = "last-update-error.txt";

/// Local binary identity compiled into the running executable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildIdentity {
    pub app_version: String,
    pub commit_sha: String,
    pub run_id: String,
    pub built_at: String,
}

impl BuildIdentity {
    pub fn current() -> Self {
        Self {
            app_version: BUILD_APP_VERSION.to_owned(),
            commit_sha: BUILD_COMMIT_SHA.to_owned(),
            run_id: BUILD_RUN_ID.to_owned(),
            built_at: BUILD_BUILT_AT.to_owned(),
        }
    }

    pub fn short_sha(&self) -> String {
        let trimmed = self.commit_sha.trim();
        if trimmed.len() >= 7 {
            trimmed[..7].to_owned()
        } else if trimmed.is_empty() {
            "dev".to_owned()
        } else {
            trimmed.to_owned()
        }
    }
}

/// Cloud release manifest matching `scripts/stage-downloads.mjs`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudManifest {
    pub schema_version: u32,
    pub app_version: String,
    pub commit_sha: String,
    pub short_sha: String,
    #[serde(default)]
    pub built_at: String,
    #[serde(default)]
    pub run_id: Option<String>,
    #[serde(default)]
    pub artifacts: Vec<CloudArtifact>,
}

/// Single installer entry inside [`CloudManifest`].
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudArtifact {
    pub id: String,
    pub filename: String,
    pub url: String,
    pub size_bytes: u64,
    pub sha256: String,
}

/// Windows installation layout used to pick `.msi` vs portable `.exe` update path.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum WindowsInstallKind {
    PerUserMsi,
    PortableExe,
}

/// Validated cloud update ready to download and apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvailableUpdate {
    pub version: String,
    pub commit_sha: String,
    pub short_sha: String,
    pub built_at: String,
    pub artifact_id: String,
    pub filename: String,
    pub url: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub install_kind: WindowsInstallKind,
}

impl AvailableUpdate {
    pub fn size_label(&self) -> String {
        format_bytes(self.size_bytes)
    }
}

#[derive(Debug)]
#[allow(dead_code)]
enum UpdaterEvent {
    UpToDate,
    UpdateFound(AvailableUpdate),
    Downloading { version: String, progress: f32 },
    Installing { version: String },
    ReadyToExit,
    Toast(String),
    Failed(String),
}

/// Non-blocking update coordinator polled once per frame by `AppSession`.
pub struct UpdateManager {
    local: BuildIdentity,
    phase: UpdatePhase,
    available: Option<AvailableUpdate>,
    receiver: Option<Receiver<UpdaterEvent>>,
    pending_toast: Option<String>,
    exit_requested: bool,
    android_ipc_dir: Option<std::path::PathBuf>,
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    last_android_status_seq: u64,
}

impl std::fmt::Debug for UpdateManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdateManager")
            .field("local", &self.local)
            .field("phase", &self.phase)
            .field("available", &self.available)
            .field("exit_requested", &self.exit_requested)
            .field("android_ipc_dir", &self.android_ipc_dir)
            .finish_non_exhaustive()
    }
}

impl Default for UpdateManager {
    fn default() -> Self {
        Self::new()
    }
}

impl UpdateManager {
    pub fn new() -> Self {
        #[allow(unused_mut)]
        let mut phase = UpdatePhase::Idle;
        #[allow(unused_mut)]
        let mut pending_toast = None;

        #[cfg(windows)]
        if let Some(dir) = resolve_windows_updates_dir() {
            if let Some(err) = take_last_update_error(&dir) {
                crate::diag::log_warn(&format!("Surfacing prior updater error: {err}"));
                pending_toast = Some(format!("Previous update failed: {err}"));
                phase = UpdatePhase::Error(err);
            }
        }

        Self {
            local: BuildIdentity::current(),
            phase,
            available: None,
            receiver: None,
            pending_toast,
            exit_requested: false,
            android_ipc_dir: None,
            last_android_status_seq: 0,
        }
    }

    /// Configure the private app-internal directory used for Android Java IPC updates.
    pub fn set_android_ipc_dir(&mut self, dir: Option<std::path::PathBuf>) {
        self.android_ipc_dir = dir;
    }

    pub fn local_identity(&self) -> &BuildIdentity {
        &self.local
    }

    pub fn phase(&self) -> &UpdatePhase {
        &self.phase
    }

    pub fn exit_requested(&self) -> bool {
        self.exit_requested
    }

    pub fn take_toast(&mut self) -> Option<String> {
        self.pending_toast.take()
    }

    /// Start an asynchronous HTTPS manifest check in a background thread.
    pub fn check_for_updates_async(&mut self) {
        if matches!(
            self.phase,
            UpdatePhase::Checking
                | UpdatePhase::Downloading { .. }
                | UpdatePhase::Installing { .. }
        ) {
            return;
        }

        #[cfg(target_os = "android")]
        {
            if let Some(ref dir) = self.android_ipc_dir {
                match write_android_update_command(dir, "check", &self.local) {
                    Ok(()) => {
                        self.phase = UpdatePhase::Checking;
                    }
                    Err(err) => {
                        self.phase = UpdatePhase::Error(err);
                    }
                }
            } else {
                self.phase = UpdatePhase::Error("Android update directory unavailable".to_owned());
            }
        }

        #[cfg(not(target_os = "android"))]
        {
            let (tx, rx) = mpsc::channel();
            self.receiver = Some(rx);
            self.phase = UpdatePhase::Checking;
            let local = self.local.clone();

            let _ = std::thread::Builder::new()
                .name("gravitation-update-check".to_owned())
                .spawn(move || {
                    run_update_check(&local, &tx);
                });
        }
    }

    /// Download, verify SHA-256, and apply the available update (Windows, Chromebook Linux `.deb`, or Android APK).
    pub fn install_available_update_async(&mut self) {
        #[cfg(target_os = "android")]
        {
            if matches!(
                self.phase,
                UpdatePhase::Downloading { .. } | UpdatePhase::Installing { .. }
            ) {
                return;
            }
            let version = match &self.phase {
                UpdatePhase::Available { version, .. } => version.clone(),
                _ => return,
            };
            if let Some(ref dir) = self.android_ipc_dir {
                match write_android_update_command(dir, "install", &self.local) {
                    Ok(()) => {
                        self.phase = UpdatePhase::Downloading {
                            version,
                            progress: 0.0,
                        };
                    }
                    Err(err) => {
                        self.phase = UpdatePhase::Error(err);
                    }
                }
            }
            return;
        }

        #[cfg(not(target_os = "android"))]
        {
            let Some(update) = self.available.clone() else {
                return;
            };
            if matches!(
                self.phase,
                UpdatePhase::Downloading { .. } | UpdatePhase::Installing { .. }
            ) {
                return;
            }

            #[cfg(windows)]
            {
                let (tx, rx) = mpsc::channel();
                self.receiver = Some(rx);
                self.phase = UpdatePhase::Downloading {
                    version: update.version.clone(),
                    progress: 0.0,
                };

                let _ = std::thread::Builder::new()
                    .name("gravitation-update-install".to_owned())
                    .spawn(move || {
                        if let Err(err) = download_and_apply_windows(&update, &tx) {
                            let _ = tx.send(UpdaterEvent::Failed(err));
                        }
                    });
            }

            #[cfg(all(not(windows), not(target_os = "android")))]
            {
                let (tx, rx) = mpsc::channel();
                self.receiver = Some(rx);
                self.phase = UpdatePhase::Downloading {
                    version: update.version.clone(),
                    progress: 0.0,
                };

                let _ = std::thread::Builder::new()
                    .name("gravitation-linux-deb-download".to_owned())
                    .spawn(move || {
                        if let Err(err) = download_and_verify_linux_deb(&update, &tx) {
                            let _ = tx.send(UpdaterEvent::Failed(err));
                            let _ = std::process::Command::new("xdg-open")
                                .arg(WEB_DOWNLOADS_PAGE_URL)
                                .spawn();
                        }
                    });
            }
        }
    }

    /// Drain pending background updater messages without blocking the render thread.
    pub fn poll(&mut self) {
        #[cfg(target_os = "android")]
        if let Some(ref dir) = self.android_ipc_dir {
            if let Some((seq, phase, toast)) =
                poll_android_update_status(dir, self.last_android_status_seq)
            {
                self.last_android_status_seq = seq;
                self.phase = phase;
                if let Some(msg) = toast {
                    self.pending_toast = Some(msg);
                }
            }
        }

        let Some(ref rx) = self.receiver else {
            return;
        };
        let mut disconnect = false;
        while let Ok(ev) = rx.try_recv() {
            match ev {
                UpdaterEvent::UpToDate => {
                    self.available = None;
                    self.phase = UpdatePhase::UpToDate;
                    disconnect = true;
                }
                UpdaterEvent::UpdateFound(update) => {
                    self.phase = UpdatePhase::Available {
                        version: update.version.clone(),
                        short_sha: update.short_sha.clone(),
                        built_at: update.built_at.clone(),
                        size_label: update.size_label(),
                        can_auto_install: true,
                    };
                    self.pending_toast = Some(format!(
                        "Update v{} ({}) available",
                        update.version, update.short_sha
                    ));
                    self.available = Some(update);
                    disconnect = true;
                }
                UpdaterEvent::Downloading { version, progress } => {
                    self.phase = UpdatePhase::Downloading { version, progress };
                }
                UpdaterEvent::Installing { version } => {
                    self.phase = UpdatePhase::Installing { version };
                }
                UpdaterEvent::ReadyToExit => {
                    self.exit_requested = true;
                    disconnect = true;
                }
                UpdaterEvent::Toast(msg) => {
                    self.pending_toast = Some(msg);
                }
                UpdaterEvent::Failed(err) => {
                    self.phase = UpdatePhase::Error(err.clone());
                    self.pending_toast = Some(format!("Update failed: {err}"));
                    disconnect = true;
                }
            }
        }
        if disconnect {
            self.receiver = None;
        }
    }
}

/// Remove stale backup `.exe.old`, helper executable, and aborted staging files from prior Windows updates.
pub fn cleanup_stale_update_artifacts() {
    #[cfg(windows)]
    {
        if let Ok(exe_path) = std::env::current_exe() {
            let old_exe = exe_path.with_extension("exe.old");
            if old_exe.exists() {
                let _ = std::fs::remove_file(&old_exe);
            }
        }
        if let Some(updates_dir) = resolve_windows_updates_dir() {
            let helper_exe = updates_dir.join("gravitation-updater.exe");
            if helper_exe.exists() {
                let _ = std::fs::remove_file(&helper_exe);
            }
            if let Ok(entries) = std::fs::read_dir(&updates_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or_default();
                    if name.starts_with("staging-")
                        && path
                            .extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("tmp"))
                    {
                        let _ = std::fs::remove_file(path);
                    }
                }
            }
        }
    }
}

/// Persist an update failure message so the relaunched app can display it in the HUD.
pub fn write_last_update_error(updates_dir: &Path, message: &str) -> Result<(), String> {
    std::fs::create_dir_all(updates_dir)
        .map_err(|err| format!("failed to ensure updates dir: {err}"))?;
    let path = updates_dir.join(LAST_UPDATE_ERROR_FILE);
    std::fs::write(&path, message.trim())
        .map_err(|err| format!("failed to write update error file: {err}"))
}

/// Read and remove any persisted update failure message from a prior detached updater run.
pub fn take_last_update_error(updates_dir: &Path) -> Option<String> {
    let path = updates_dir.join(LAST_UPDATE_ERROR_FILE);
    let raw = std::fs::read_to_string(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

/// Detect whether the running executable lives in the per-user `WiX` MSI install directory.
pub fn detect_windows_install_kind(exe_path: &Path) -> WindowsInstallKind {
    let lower = exe_path.to_string_lossy().to_ascii_lowercase();
    let normalized = lower.replace('/', "\\");
    if normalized.contains("\\programs\\gravitation\\") && normalized.ends_with("\\gravitation.exe")
    {
        WindowsInstallKind::PerUserMsi
    } else {
        WindowsInstallKind::PortableExe
    }
}

/// Parse a `major.minor.patch` semver tuple (ignores optional leading `v` and pre-release suffix).
pub fn parse_semver_tuple(raw: &str) -> Option<(u64, u64, u64)> {
    let stripped = raw.trim().trim_start_matches('v');
    let mut parts = stripped.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch_part = parts.next()?.split('-').next()?;
    let patch = patch_part.parse::<u64>().ok()?;
    Some((major, minor, patch))
}

/// Return true if `hash` is exactly 64 ASCII hexadecimal characters.
pub fn is_valid_sha256_hex(hash: &str) -> bool {
    hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Validate a manifest artifact filename against path traversal and unexpected extensions.
pub fn is_safe_artifact_filename(name: &str) -> bool {
    if name.is_empty() || name.contains('/') || name.contains('\\') || name.contains("..") {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    std::path::Path::new(&lower)
        .extension()
        .is_some_and(|ext| matches!(ext.to_str(), Some("msi" | "exe" | "deb" | "apk")))
}

/// Enforce the hardcoded HTTPS download URL prefix allow-list.
pub fn is_safe_download_url(url: &str) -> bool {
    url.starts_with(ALLOWED_DOWNLOAD_PREFIX)
        && !url.chars().any(char::is_control)
        && !url.contains(char::is_whitespace)
}

/// Extract `(scheme, host)` from an absolute URL while rejecting `userInfo`, control chars, or whitespace.
fn parse_url_scheme_and_host(url: &str) -> Result<(String, String), String> {
    if url.is_empty() || url.chars().any(char::is_control) || url.contains(char::is_whitespace) {
        return Err("URL contains invalid whitespace or control characters".to_owned());
    }
    let (scheme, rest) = url
        .split_once("://")
        .ok_or_else(|| format!("URL missing scheme: {url}"))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty() {
        return Err(format!("URL missing host: {url}"));
    }
    if authority.contains('@') {
        return Err("blocked URL containing userInfo".to_owned());
    }
    let host = if authority.starts_with('[') {
        authority
            .split_once(']')
            .map_or_default(|(h, _)| format!("{h}]"))
    } else {
        authority
            .split_once(':')
            .map_or(authority, |(h, _)| h)
            .to_owned()
    };
    if host.is_empty() {
        return Err(format!("URL has empty host: {url}"));
    }
    Ok((scheme.to_ascii_lowercase(), host.to_ascii_lowercase()))
}

/// Resolve a relative or absolute HTTP `Location` header against `current_url`.
fn resolve_redirect_url(current_url: &str, location: &str) -> Result<String, String> {
    let trimmed = location.trim();
    if trimmed.is_empty() {
        return Err("redirect response missing Location header".to_owned());
    }
    if trimmed.contains("://") {
        return Ok(trimmed.to_owned());
    }
    let (scheme, rest) = current_url
        .split_once("://")
        .ok_or_else(|| "current URL missing scheme".to_owned())?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if trimmed.starts_with('/') {
        Ok(format!("{scheme}://{authority}{trimmed}"))
    } else {
        let path_part = rest.get(authority.len()..).unwrap_or("/");
        let base_dir =
            path_part
                .rsplit_once('/')
                .map_or("/", |(dir, _)| if dir.is_empty() { "/" } else { dir });
        Ok(format!(
            "{scheme}://{authority}{}/{trimmed}",
            base_dir.trim_end_matches('/')
        ))
    }
}

/// Enforce HTTPS-only allow-listed hosts (with an opt-in loopback flag strictly for local unit tests).
pub fn validate_redirect_target(url: &str, allow_loopback: bool) -> Result<(), String> {
    let (scheme, host) = parse_url_scheme_and_host(url)?;
    if allow_loopback && scheme == "http" && (host == "127.0.0.1" || host == "localhost") {
        return Ok(());
    }
    if scheme != "https" {
        return Err(format!("blocked non-HTTPS redirect protocol: {scheme}"));
    }
    if !ALLOWED_DOWNLOAD_HOSTS.contains(&host.as_str()) {
        return Err(format!("blocked redirect to untrusted host: {host}"));
    }
    Ok(())
}

/// Compare two ISO-8601 UTC timestamps (`YYYY-MM-DDTHH:MM:SS...Z`) when both are well-formed.
fn compare_iso_built_at(local: &str, remote: &str) -> Option<std::cmp::Ordering> {
    let norm = |s: &str| -> Option<String> {
        let trimmed = s.trim();
        if trimmed.len() >= 19 && trimmed.as_bytes().get(10) == Some(&b'T') {
            Some(trimmed[..19].to_owned())
        } else {
            None
        }
    };
    let l = norm(local)?;
    let r = norm(remote)?;
    Some(r.cmp(&l))
}

/// Decide whether `remote` is newer than the currently running `local` build.
pub fn is_newer_release(local: &BuildIdentity, remote: &CloudManifest) -> bool {
    if remote.schema_version != 1 {
        return false;
    }
    let local_ver = parse_semver_tuple(&local.app_version);
    let remote_ver = parse_semver_tuple(&remote.app_version);
    if let (Some(lv), Some(rv)) = (local_ver, remote_ver) {
        if rv > lv {
            return true;
        }
        if rv < lv {
            return false;
        }
    }

    if let (Some(local_run), Some(remote_run)) = (
        local.run_id.trim().parse::<u64>().ok(),
        remote
            .run_id
            .as_deref()
            .and_then(|s| s.trim().parse::<u64>().ok()),
    ) {
        if remote_run > local_run {
            return true;
        }
        if remote_run < local_run {
            return false;
        }
    }

    if let Some(ord) = compare_iso_built_at(&local.built_at, &remote.built_at) {
        if ord == std::cmp::Ordering::Greater {
            return true;
        }
        if ord == std::cmp::Ordering::Less {
            return false;
        }
    }

    let local_sha = local.commit_sha.trim();
    let remote_sha = remote.commit_sha.trim();
    if !local_sha.is_empty()
        && !local_sha.eq_ignore_ascii_case("dev")
        && !local_sha.eq_ignore_ascii_case("unknown")
        && !remote_sha.is_empty()
        && !remote_sha.eq_ignore_ascii_case("unknown")
    {
        return !remote_sha.eq_ignore_ascii_case(local_sha);
    }

    false
}

/// Target platform family used to pick the matching installer artifact ID.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum UpdateTargetPlatform {
    Windows,
    LinuxChromebook,
    AndroidFire,
}

/// Choose and strictly validate the best installer artifact for `platform` from `manifest`.
pub fn select_platform_update_artifact(
    manifest: &CloudManifest,
    install_kind: WindowsInstallKind,
    platform: UpdateTargetPlatform,
) -> Option<AvailableUpdate> {
    if manifest.schema_version != 1 {
        return None;
    }

    let preferred_ids: &[&str] = match platform {
        UpdateTargetPlatform::Windows => match install_kind {
            WindowsInstallKind::PerUserMsi => &["windows-msi", "windows-exe"],
            WindowsInstallKind::PortableExe => &["windows-exe", "windows-msi"],
        },
        UpdateTargetPlatform::LinuxChromebook => &["chromebook-linux-deb"],
        UpdateTargetPlatform::AndroidFire => &["fire-android-apk"],
    };

    for &wanted_id in preferred_ids {
        if let Some(artifact) = manifest.artifacts.iter().find(|a| a.id == wanted_id) {
            if !is_safe_artifact_filename(&artifact.filename)
                || !is_safe_download_url(&artifact.url)
                || !is_valid_sha256_hex(&artifact.sha256)
                || artifact.size_bytes == 0
                || artifact.size_bytes > MAX_UPDATE_BYTES
            {
                continue;
            }
            return Some(AvailableUpdate {
                version: manifest.app_version.clone(),
                commit_sha: manifest.commit_sha.clone(),
                short_sha: manifest.short_sha.clone(),
                built_at: manifest.built_at.clone(),
                artifact_id: artifact.id.clone(),
                filename: artifact.filename.clone(),
                url: artifact.url.clone(),
                size_bytes: artifact.size_bytes,
                sha256: artifact.sha256.to_ascii_lowercase(),
                install_kind,
            });
        }
    }

    None
}

/// Choose and strictly validate the best Windows installer artifact from `manifest`.
pub fn select_update_artifact(
    manifest: &CloudManifest,
    install_kind: WindowsInstallKind,
) -> Option<AvailableUpdate> {
    select_platform_update_artifact(manifest, install_kind, UpdateTargetPlatform::Windows)
}

/// Status JSON written atomically by Android's `MainActivity.java` updater.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AndroidUpdateStatus {
    pub seq: u64,
    pub phase: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub short_sha: String,
    #[serde(default)]
    pub built_at: String,
    #[serde(default)]
    pub size_label: String,
    #[serde(default)]
    pub progress: f32,
    #[serde(default)]
    pub message: String,
}

/// Write a command (`check` or `install`) for Android's `MainActivity.java` updater poller.
pub fn write_android_update_command(
    ipc_dir: &Path,
    cmd: &str,
    local: &BuildIdentity,
) -> Result<(), String> {
    std::fs::create_dir_all(ipc_dir).map_err(|err| format!("failed to ensure ipc dir: {err}"))?;
    let payload = format!(
        "{cmd}|{}|{}|{}|{}",
        local.app_version.trim(),
        local.commit_sha.trim(),
        local.run_id.trim(),
        local.built_at.trim()
    );
    let tmp_path = ipc_dir.join("update_cmd.txt.tmp");
    let final_path = ipc_dir.join("update_cmd.txt");
    std::fs::write(&tmp_path, payload)
        .map_err(|err| format!("failed to write update command: {err}"))?;
    std::fs::rename(&tmp_path, &final_path)
        .map_err(|err| format!("failed to publish update command: {err}"))?;
    Ok(())
}

/// Parse an Android `update_status.json` payload into a HUD [`UpdatePhase`] and optional toast.
pub fn parse_android_update_status(
    json: &str,
    last_seq: u64,
) -> Option<(u64, UpdatePhase, Option<String>)> {
    let status: AndroidUpdateStatus = serde_json::from_str(json).ok()?;
    if status.seq <= last_seq {
        return None;
    }
    let toast = if status.message.trim().is_empty() {
        None
    } else {
        Some(status.message.trim().to_owned())
    };
    let phase = match status.phase.as_str() {
        "checking" => UpdatePhase::Checking,
        "upToDate" => UpdatePhase::UpToDate,
        "available" => UpdatePhase::Available {
            version: status.version,
            short_sha: status.short_sha,
            built_at: status.built_at,
            size_label: status.size_label,
            can_auto_install: true,
        },
        "downloading" => UpdatePhase::Downloading {
            version: status.version,
            progress: status.progress.clamp(0.0, 1.0),
        },
        "installing" => UpdatePhase::Installing {
            version: status.version,
        },
        "error" => UpdatePhase::Error(
            toast
                .clone()
                .unwrap_or_else(|| "Android update failed".to_owned()),
        ),
        _ => UpdatePhase::Idle,
    };
    Some((status.seq, phase, toast))
}

#[allow(dead_code)]
fn poll_android_update_status(
    ipc_dir: &Path,
    last_seq: u64,
) -> Option<(u64, UpdatePhase, Option<String>)> {
    let path = ipc_dir.join("update_status.json");
    let raw = std::fs::read_to_string(path).ok()?;
    parse_android_update_status(&raw, last_seq)
}

/// Compute lowercase hex SHA-256 digest for a file on disk.
pub fn compute_file_sha256(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|err| format!("failed to open file: {err}"))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0_u8; 64 * 1024].into_boxed_slice();
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|err| format!("failed to read file: {err}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// Atomically swap `target_exe` with `staged_exe`, verify SHA-256, and roll back on error.
pub fn apply_exe_update_files(staged_exe: &Path, target_exe: &Path) -> Result<(), String> {
    if !staged_exe.is_file() {
        return Err(format!("staged exe missing: {}", staged_exe.display()));
    }
    let expected_sha = compute_file_sha256(staged_exe)?;
    let backup_exe = target_exe.with_extension("exe.old");
    if backup_exe.exists() {
        let _ = std::fs::remove_file(&backup_exe);
    }

    if target_exe.exists() {
        std::fs::rename(target_exe, &backup_exe)
            .map_err(|err| format!("failed to back up current executable: {err}"))?;
    }

    let copy_res = std::fs::copy(staged_exe, target_exe)
        .map_err(|err| format!("failed to copy updated executable: {err}"))
        .and_then(|_| {
            let installed_sha = compute_file_sha256(target_exe)?;
            if !installed_sha.eq_ignore_ascii_case(&expected_sha) {
                return Err("installed executable SHA-256 mismatch".to_owned());
            }
            Ok(())
        });

    if let Err(err) = copy_res {
        if target_exe.exists() {
            let _ = std::fs::remove_file(target_exe);
        }
        if backup_exe.exists() {
            let _ = std::fs::rename(&backup_exe, target_exe);
        }
        return Err(err);
    }

    let _ = std::fs::remove_file(staged_exe);
    Ok(())
}

/// Builds direct `msiexec.exe` argument list (with verbose log) without invoking any shell interpreter.
#[cfg(any(windows, test))]
pub fn build_msiexec_args(staged_msi: &Path, msi_log_path: &Path) -> Vec<String> {
    vec![
        "/i".to_owned(),
        staged_msi.to_string_lossy().into_owned(),
        "/passive".to_owned(),
        "/norestart".to_owned(),
        "/l*v".to_owned(),
        msi_log_path.to_string_lossy().into_owned(),
    ]
}

fn format_bytes(bytes: u64) -> String {
    const MIB: f64 = 1024.0 * 1024.0;
    const KIB: f64 = 1024.0;
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / MIB)
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / KIB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(not(target_os = "android"))]
fn open_validated_get(
    initial_url: &str,
    allow_loopback: bool,
    connect_timeout: Duration,
    read_timeout: Duration,
) -> Result<ureq::Response, String> {
    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout_connect(connect_timeout)
        .timeout_read(read_timeout)
        .build();

    let mut current_url = initial_url.to_owned();
    for hop in 0..=MAX_REDIRECT_HOPS {
        match agent.get(&current_url).call() {
            Ok(resp) => {
                if matches!(resp.status(), 301 | 302 | 303 | 307 | 308) {
                    if hop >= MAX_REDIRECT_HOPS {
                        return Err(format!("too many redirects (max {MAX_REDIRECT_HOPS})"));
                    }
                    let location = resp
                        .header("Location")
                        .ok_or_else(|| "redirect missing Location header".to_owned())?;
                    let next_url = resolve_redirect_url(&current_url, location)?;
                    validate_redirect_target(&next_url, allow_loopback)?;
                    current_url = next_url;
                } else {
                    return Ok(resp);
                }
            }
            Err(err) => return Err(format!("HTTP request failed: {err}")),
        }
    }
    Err(format!("too many redirects (max {MAX_REDIRECT_HOPS})"))
}

/// Fetch and parse a release manifest JSON payload with a strict size limit.
#[cfg(not(target_os = "android"))]
pub fn fetch_manifest_from_url(url: &str, allow_loopback: bool) -> Result<CloudManifest, String> {
    let response = open_validated_get(
        url,
        allow_loopback,
        Duration::from_secs(10),
        Duration::from_secs(20),
    )?;
    let mut reader = response
        .into_reader()
        .take((MAX_MANIFEST_BYTES as u64).saturating_add(1));
    let mut body = Vec::new();
    reader
        .read_to_end(&mut body)
        .map_err(|err| format!("manifest read failed: {err}"))?;
    if body.len() > MAX_MANIFEST_BYTES {
        return Err(format!(
            "manifest exceeded maximum allowed size ({MAX_MANIFEST_BYTES} bytes)"
        ));
    }
    serde_json::from_slice(&body).map_err(|err| format!("manifest parse failed: {err}"))
}

/// Stream an update binary to `dest_tmp`, validate redirects & max size, and enforce exact SHA-256.
#[cfg(not(target_os = "android"))]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn download_and_verify_to_file(
    url: &str,
    expected_sha256: &str,
    expected_size: u64,
    dest_tmp: &Path,
    allow_loopback: bool,
    mut on_progress: impl FnMut(f32),
) -> Result<u64, String> {
    if !is_valid_sha256_hex(expected_sha256) {
        return Err("expected SHA-256 hash is invalid".to_owned());
    }
    if expected_size == 0 || expected_size > MAX_UPDATE_BYTES {
        return Err("expected update size is invalid".to_owned());
    }
    if allow_loopback {
        validate_redirect_target(url, true)?;
    } else if !is_safe_download_url(url) {
        return Err("update URL failed allow-list validation".to_owned());
    }

    let response = open_validated_get(
        url,
        allow_loopback,
        Duration::from_secs(15),
        Duration::from_secs(60),
    )?;

    let mut reader = response.into_reader();
    let mut out_file =
        File::create(dest_tmp).map_err(|err| format!("failed to create staging file: {err}"))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0_u8; 64 * 1024].into_boxed_slice();
    let mut downloaded: u64 = 0;
    let mut last_pct_reported: u32 = 0;

    loop {
        let n = match reader.read(&mut buf) {
            Ok(n) => n,
            Err(err) => {
                drop(out_file);
                let _ = std::fs::remove_file(dest_tmp);
                return Err(format!("download stream error: {err}"));
            }
        };
        if n == 0 {
            break;
        }
        downloaded = downloaded.saturating_add(n as u64);
        if downloaded > MAX_UPDATE_BYTES {
            drop(out_file);
            let _ = std::fs::remove_file(dest_tmp);
            return Err("downloaded update exceeded maximum allowed size".to_owned());
        }
        hasher.update(&buf[..n]);
        if let Err(err) = out_file.write_all(&buf[..n]) {
            drop(out_file);
            let _ = std::fs::remove_file(dest_tmp);
            return Err(format!("failed to write staged update: {err}"));
        }
        let progress = (downloaded as f32 / expected_size.max(1) as f32).clamp(0.0, 1.0);
        let pct = (progress * 100.0) as u32;
        if pct >= last_pct_reported.saturating_add(2) || pct == 100 {
            last_pct_reported = pct;
            on_progress(progress);
        }
    }

    if let Err(err) = out_file.flush() {
        drop(out_file);
        let _ = std::fs::remove_file(dest_tmp);
        return Err(format!("failed to flush staged update: {err}"));
    }
    drop(out_file);

    let computed_sha = format!("{:x}", hasher.finalize());
    if !computed_sha.eq_ignore_ascii_case(expected_sha256) {
        let _ = std::fs::remove_file(dest_tmp);
        return Err("SHA-256 integrity verification failed — deleted staged file".to_owned());
    }

    Ok(downloaded)
}

#[cfg(not(target_os = "android"))]
fn run_update_check(local: &BuildIdentity, tx: &Sender<UpdaterEvent>) {
    let cache_bust = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let url = format!("{CLOUD_MANIFEST_URL}?t={cache_bust}");
    crate::diag::log_info(&format!(
        "Checking for updates: local=v{} ({}) built='{}'",
        local.app_version,
        local.short_sha(),
        local.built_at
    ));

    let manifest = match fetch_manifest_from_url(&url, false) {
        Ok(parsed) => parsed,
        Err(err) => {
            crate::diag::log_warn(&format!("Update check failed: {err}"));
            let _ = tx.send(UpdaterEvent::Failed(err));
            return;
        }
    };

    if !is_newer_release(local, &manifest) {
        crate::diag::log_info(&format!(
            "App is up to date (remote=v{} {}, built='{}')",
            manifest.app_version, manifest.short_sha, manifest.built_at
        ));
        let _ = tx.send(UpdaterEvent::UpToDate);
        return;
    }

    let install_kind = std::env::current_exe().map_or(WindowsInstallKind::PortableExe, |p| {
        detect_windows_install_kind(&p)
    });

    let platform = if cfg!(windows) {
        UpdateTargetPlatform::Windows
    } else if cfg!(target_os = "android") {
        UpdateTargetPlatform::AndroidFire
    } else {
        UpdateTargetPlatform::LinuxChromebook
    };
    if let Some(update) = select_platform_update_artifact(&manifest, install_kind, platform) {
        crate::diag::log_info(&format!(
            "Update available: v{} ({}) built='{}' artifact={} ({} bytes)",
            update.version, update.short_sha, update.built_at, update.filename, update.size_bytes
        ));
        let _ = tx.send(UpdaterEvent::UpdateFound(update));
    } else {
        let _ = tx.send(UpdaterEvent::Failed(
            "no valid update package found in manifest".to_owned(),
        ));
    }
}

#[cfg(all(not(windows), not(target_os = "android")))]
fn download_and_verify_linux_deb(
    update: &AvailableUpdate,
    tx: &Sender<UpdaterEvent>,
) -> Result<(), String> {
    if !is_safe_download_url(&update.url)
        || !is_safe_artifact_filename(&update.filename)
        || !is_valid_sha256_hex(&update.sha256)
        || update.size_bytes == 0
        || update.size_bytes > MAX_UPDATE_BYTES
    {
        return Err("update metadata failed security validation".to_owned());
    }

    let home = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .ok_or_else(|| "HOME environment variable unavailable".to_owned())?;
    let downloads_dir = home.join("Downloads");
    std::fs::create_dir_all(&downloads_dir)
        .map_err(|err| format!("failed to access ~/Downloads: {err}"))?;
    let canonical_dir = std::fs::canonicalize(&downloads_dir).unwrap_or(downloads_dir);
    let tmp_path = canonical_dir.join(format!(".{}.tmp", update.filename));
    let final_path = canonical_dir.join(&update.filename);
    if !tmp_path.starts_with(&canonical_dir) || !final_path.starts_with(&canonical_dir) {
        return Err("refusing to write outside ~/Downloads".to_owned());
    }

    crate::diag::log_info(&format!(
        "Downloading Linux .deb update v{} from {}",
        update.version, update.url
    ));
    download_and_verify_to_file(
        &update.url,
        &update.sha256,
        update.size_bytes,
        &tmp_path,
        false,
        |progress| {
            let _ = tx.send(UpdaterEvent::Downloading {
                version: update.version.clone(),
                progress,
            });
        },
    )?;

    std::fs::rename(&tmp_path, &final_path)
        .map_err(|err| format!("failed to save .deb in ~/Downloads: {err}"))?;
    crate::diag::log_info(&format!(
        "Verified Linux .deb update saved to {}",
        final_path.display()
    ));
    let _ = tx.send(UpdaterEvent::Toast(format!(
        "Saved verified v{} to ~/Downloads/{} — double-click in Files to install",
        update.version, update.filename
    )));
    let _ = tx.send(UpdaterEvent::UpToDate);
    let _ = std::process::Command::new("xdg-open")
        .arg(&canonical_dir)
        .spawn();
    Ok(())
}

#[cfg(windows)]
fn resolve_windows_updates_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .map(|base| base.join("Gravitation").join("updates"))
        .or_else(|| Some(std::env::temp_dir().join("GravitationUpdates")))
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn wait_for_parent_pid_exit(pid: u32, timeout_ms: u32) {
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE,
    };

    if pid == 0 {
        return;
    }
    let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
    if handle.is_null() {
        return;
    }
    let wait_res = unsafe { WaitForSingleObject(handle, timeout_ms) };
    unsafe {
        CloseHandle(handle);
    }
    if wait_res != WAIT_OBJECT_0 {
        crate::diag::log_warn(&format!(
            "Timed out or got non-zero wait status ({wait_res}) waiting for parent pid={pid}"
        ));
    }
}

/// Execute a detached Windows update helper command after the parent process exits.
#[cfg(windows)]
pub fn run_update_helper(mode: &WindowsUpdateHelperMode) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const DETACHED_PROCESS: u32 = 0x0000_0008;

    let updates_dir = resolve_windows_updates_dir()
        .unwrap_or_else(|| std::env::temp_dir().join("GravitationUpdates"));
    let _ = std::fs::create_dir_all(&updates_dir);

    match mode {
        WindowsUpdateHelperMode::ApplyMsi {
            wait_pid,
            msi_path,
            relaunch_exe,
        } => {
            crate::diag::log_info(&format!(
                "MSI updater helper waiting for pid={wait_pid}, msi={}",
                msi_path.display()
            ));
            wait_for_parent_pid_exit(*wait_pid, 30_000);
            let msi_log = updates_dir.join("msi-update.log");
            let args = build_msiexec_args(msi_path, &msi_log);
            let status = Command::new("msiexec.exe")
                .args(&args)
                .status()
                .map_err(|err| {
                    let msg = format!("failed to launch msiexec.exe: {err}");
                    let _ = write_last_update_error(&updates_dir, &msg);
                    msg
                })?;
            let code = status.code().unwrap_or(-1);
            crate::diag::log_info(&format!(
                "msiexec.exe exited with code {code} (log={})",
                msi_log.display()
            ));
            if code != 0 && code != 3010 {
                let msg = format!("MSI installer exited with code {code} (see msi-update.log)");
                let _ = write_last_update_error(&updates_dir, &msg);
                let _ = Command::new(relaunch_exe)
                    .creation_flags(CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS)
                    .spawn();
                return Err(msg);
            }
            let _ = std::fs::remove_file(msi_path);
            Command::new(relaunch_exe)
                .creation_flags(CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS)
                .spawn()
                .map_err(|err| format!("MSI updated, but failed to relaunch: {err}"))?;
            Ok(())
        }
        WindowsUpdateHelperMode::ApplyExe {
            wait_pid,
            staged_exe,
            target_exe,
        } => {
            crate::diag::log_info(&format!(
                "EXE updater helper waiting for pid={wait_pid}, staged={}",
                staged_exe.display()
            ));
            wait_for_parent_pid_exit(*wait_pid, 30_000);
            if let Err(err) = apply_exe_update_files(staged_exe, target_exe) {
                let _ = write_last_update_error(&updates_dir, &err);
                let _ = Command::new(target_exe)
                    .creation_flags(CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS)
                    .spawn();
                return Err(err);
            }
            Command::new(target_exe)
                .creation_flags(CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS)
                .spawn()
                .map_err(|err| format!("EXE updated, but failed to relaunch: {err}"))?;
            Ok(())
        }
    }
}

/// Non-Windows stub for the detached Windows update helper CLI flag.
#[cfg(not(windows))]
pub fn run_update_helper(_mode: &WindowsUpdateHelperMode) -> Result<(), String> {
    Err("detached update helper mode is only supported on Windows".to_owned())
}

#[cfg(windows)]
fn download_and_apply_windows(
    update: &AvailableUpdate,
    tx: &Sender<UpdaterEvent>,
) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    if !is_safe_download_url(&update.url)
        || !is_safe_artifact_filename(&update.filename)
        || !is_valid_sha256_hex(&update.sha256)
        || update.size_bytes == 0
        || update.size_bytes > MAX_UPDATE_BYTES
    {
        return Err("update metadata failed security validation".to_owned());
    }

    let updates_dir =
        resolve_windows_updates_dir().ok_or_else(|| "could not resolve updates dir".to_owned())?;
    std::fs::create_dir_all(&updates_dir)
        .map_err(|err| format!("failed to create updates directory: {err}"))?;
    let canonical_dir = std::fs::canonicalize(&updates_dir).unwrap_or(updates_dir.clone());

    let staging_name = format!("staging-{}.tmp", update.filename);
    let staging_path = canonical_dir.join(&staging_name);
    if !staging_path.starts_with(&canonical_dir) {
        return Err("refusing to write outside updates directory".to_owned());
    }

    crate::diag::log_info(&format!(
        "Downloading Windows update v{} ({}) from {}",
        update.version, update.artifact_id, update.url
    ));
    download_and_verify_to_file(
        &update.url,
        &update.sha256,
        update.size_bytes,
        &staging_path,
        false,
        |progress| {
            let _ = tx.send(UpdaterEvent::Downloading {
                version: update.version.clone(),
                progress,
            });
        },
    )?;

    let _ = tx.send(UpdaterEvent::Installing {
        version: update.version.clone(),
    });

    let current_exe =
        std::env::current_exe().map_err(|err| format!("failed to resolve current exe: {err}"))?;
    let helper_exe = canonical_dir.join("gravitation-updater.exe");
    std::fs::copy(&current_exe, &helper_exe)
        .map_err(|err| format!("failed to prepare updater helper: {err}"))?;
    let parent_pid = std::process::id().to_string();

    if update.artifact_id == "windows-exe" {
        let staged_exe = canonical_dir.join(&update.filename);
        if staged_exe.exists() {
            let _ = std::fs::remove_file(&staged_exe);
        }
        std::fs::rename(&staging_path, &staged_exe)
            .map_err(|err| format!("failed to finalize staged EXE: {err}"))?;
        crate::diag::log_info(&format!(
            "Spawning detached EXE updater helper: {}",
            helper_exe.display()
        ));
        Command::new(&helper_exe)
            .arg("--apply-exe-update")
            .arg(&parent_pid)
            .arg(&staged_exe)
            .arg(&current_exe)
            .creation_flags(CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS | CREATE_NO_WINDOW)
            .spawn()
            .map_err(|err| format!("failed to spawn EXE updater helper: {err}"))?;
    } else {
        let staged_msi = canonical_dir.join(&update.filename);
        if !staged_msi.starts_with(&canonical_dir) {
            let _ = std::fs::remove_file(&staging_path);
            return Err("refusing to write MSI outside updates directory".to_owned());
        }
        if staged_msi.exists() {
            let _ = std::fs::remove_file(&staged_msi);
        }
        std::fs::rename(&staging_path, &staged_msi)
            .map_err(|err| format!("failed to finalize staged MSI: {err}"))?;
        crate::diag::log_info(&format!(
            "Spawning detached MSI updater helper: {} (msi={})",
            helper_exe.display(),
            staged_msi.display()
        ));
        Command::new(&helper_exe)
            .arg("--apply-msi-update")
            .arg(&parent_pid)
            .arg(&staged_msi)
            .arg(&current_exe)
            .creation_flags(CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS | CREATE_NO_WINDOW)
            .spawn()
            .map_err(|err| format!("failed to spawn MSI updater helper: {err}"))?;
    }

    let _ = tx.send(UpdaterEvent::ReadyToExit);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fmt::Write as _;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;

    const VALID_SHA: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    type MockHttpResponse = (String, Vec<(String, String)>, Vec<u8>);

    fn spawn_http_server(
        responses: Vec<MockHttpResponse>,
    ) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let addr = listener.local_addr().expect("local addr");
        let handle = std::thread::spawn(move || {
            for (status, headers, body) in responses {
                let (mut stream, _) = listener.accept().expect("accept client");
                let mut reader = BufReader::new(stream.try_clone().expect("clone stream"));
                let mut line = String::new();
                loop {
                    line.clear();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                        break;
                    }
                }
                let mut head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n",
                    body.len()
                );
                for (k, v) in headers {
                    let _ = write!(head, "{k}: {v}\r\n");
                }
                head.push_str("\r\n");
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
                let _ = stream.flush();
            }
        });
        (format!("http://127.0.0.1:{}", addr.port()), handle)
    }

    fn sample_manifest(version: &str, sha: &str, run_id: Option<&str>) -> CloudManifest {
        CloudManifest {
            schema_version: 1,
            app_version: version.to_owned(),
            commit_sha: sha.to_owned(),
            short_sha: sha.chars().take(7).collect(),
            built_at: "2026-12-27T16:00:00Z".to_owned(),
            run_id: run_id.map(str::to_owned),
            artifacts: vec![
                CloudArtifact {
                    id: "windows-msi".to_owned(),
                    filename: "Gravitation-Windows-x86_64.msi".to_owned(),
                    url: format!("{ALLOWED_DOWNLOAD_PREFIX}latest/Gravitation-Windows-x86_64.msi"),
                    size_bytes: 12_000_000,
                    sha256: VALID_SHA.to_owned(),
                },
                CloudArtifact {
                    id: "windows-exe".to_owned(),
                    filename: "Gravitation-Windows-x86_64.exe".to_owned(),
                    url: format!("{ALLOWED_DOWNLOAD_PREFIX}latest/Gravitation-Windows-x86_64.exe"),
                    size_bytes: 19_000_000,
                    sha256: VALID_SHA.to_owned(),
                },
            ],
        }
    }

    #[test]
    fn semver_run_id_and_built_at_comparison_detects_newer_builds() {
        let local = BuildIdentity {
            app_version: "2.0.18".to_owned(),
            commit_sha: "aaaaaaa1111111".to_owned(),
            run_id: "50643472751".to_owned(),
            built_at: "2026-12-27T15:00:00Z".to_owned(),
        };
        assert!(is_newer_release(
            &local,
            &sample_manifest("2.0.19", "bbbbbbb2222222", Some("50643472752"))
        ));
        assert!(is_newer_release(
            &local,
            &sample_manifest("2.0.18", "bbbbbbb2222222", Some("50643472759"))
        ));
        // Same version & run_id -> newer built_at wins.
        assert!(is_newer_release(
            &local,
            &sample_manifest("2.0.18", "aaaaaaa1111111", Some("50643472751"))
        ));
        // Older built_at with same version & run_id is NOT newer.
        let mut older_time = sample_manifest("2.0.18", "bbbbbbb2222222", Some("50643472751"));
        older_time.built_at = "2026-12-27T14:00:00Z".to_owned();
        assert!(!is_newer_release(&local, &older_time));

        let mut same = sample_manifest("2.0.18", "aaaaaaa1111111", Some("50643472751"));
        same.built_at = "2026-12-27T15:00:00Z".to_owned();
        assert!(!is_newer_release(&local, &same));
        assert!(!is_newer_release(
            &local,
            &sample_manifest("2.0.17", "bbbbbbb2222222", Some("50643472799"))
        ));

        let dev_local = BuildIdentity {
            app_version: "2.0.0-dev".to_owned(),
            commit_sha: "dev".to_owned(),
            run_id: String::new(),
            built_at: String::new(),
        };
        assert!(is_newer_release(
            &dev_local,
            &sample_manifest("2.0.19", "bbbbbbb2222222", Some("50643472752"))
        ));
    }

    #[test]
    fn allowed_download_hosts_include_release_assets_and_reject_spoofs() {
        assert!(validate_redirect_target(
            "https://github.com/peteclodi/gravitation-releases/releases/download/latest/a.msi",
            false
        )
        .is_ok());
        assert!(validate_redirect_target(
            "https://release-assets.githubusercontent.com/github-production-release-asset/123/a.msi",
            false
        )
        .is_ok());
        assert!(validate_redirect_target(
            "https://objects.githubusercontent.com/github-production-release-asset/123/a.msi",
            false
        )
        .is_ok());
        assert!(validate_redirect_target(
            "https://github-releases.githubusercontent.com/123/a.msi",
            false
        )
        .is_ok());
        assert!(validate_redirect_target("http://github.com/a.msi", false).is_err());
        assert!(validate_redirect_target("https://evil.example/a.msi", false).is_err());
        assert!(validate_redirect_target("https://github.com.evil.example/a.msi", false).is_err());
        assert!(validate_redirect_target("https://github.com@evil.example/a.msi", false).is_err());
    }

    #[test]
    fn manifest_validation_rejects_untrusted_urls_bad_sha_and_traversal() {
        let mut manifest = sample_manifest("2.0.20", "ccccccc3333333", Some("100"));
        manifest.artifacts[0].url =
            "http://github.com/peteclodi/gravitation-releases/releases/download/latest/a.msi"
                .to_owned();
        manifest.artifacts[1].filename = "../evil.exe".to_owned();
        assert!(select_update_artifact(&manifest, WindowsInstallKind::PerUserMsi).is_none());

        let mut bad_sha = sample_manifest("2.0.20", "ccccccc3333333", Some("100"));
        bad_sha.artifacts[0].sha256 = "not-a-sha".to_owned();
        bad_sha.artifacts[1].size_bytes = MAX_UPDATE_BYTES + 1;
        assert!(select_update_artifact(&bad_sha, WindowsInstallKind::PerUserMsi).is_none());
    }

    #[test]
    fn artifact_selection_picks_msi_for_installed_and_exe_for_portable() {
        let manifest = sample_manifest("2.0.20", "ccccccc3333333", Some("100"));

        let msi_kind = detect_windows_install_kind(Path::new(
            r"C:\Users\user\AppData\Local\Programs\Gravitation\gravitation.exe",
        ));
        assert_eq!(msi_kind, WindowsInstallKind::PerUserMsi);
        let msi_update = select_update_artifact(&manifest, msi_kind).expect("msi update");
        assert_eq!(msi_update.artifact_id, "windows-msi");
        assert_eq!(msi_update.built_at, "2026-12-27T16:00:00Z");

        let portable_kind =
            detect_windows_install_kind(Path::new(r"C:\Users\user\Downloads\gravitation.exe"));
        assert_eq!(portable_kind, WindowsInstallKind::PortableExe);
        let exe_update = select_update_artifact(&manifest, portable_kind).expect("exe update");
        assert_eq!(exe_update.artifact_id, "windows-exe");
    }

    #[test]
    fn http_manifest_fetch_and_version_check_end_to_end() {
        let body = serde_json::json!({
            "schemaVersion": 1,
            "appVersion": "2.0.48",
            "commitSha": "abcdef0123456789",
            "shortSha": "abcdef0",
            "builtAt": "2026-12-27T19:00:00Z",
            "runId": "999",
            "artifacts": []
        })
        .to_string();
        let (base, handle) = spawn_http_server(vec![(
            "200 OK".to_owned(),
            vec![("Content-Type".to_owned(), "application/json".to_owned())],
            body.into_bytes(),
        )]);

        let manifest = fetch_manifest_from_url(&format!("{base}/manifest.json"), true)
            .expect("fetch manifest");
        handle.join().expect("server thread");

        assert_eq!(manifest.app_version, "2.0.48");
        assert_eq!(manifest.built_at, "2026-12-27T19:00:00Z");
        let older = BuildIdentity {
            app_version: "2.0.41".to_owned(),
            commit_sha: "c50a19b".to_owned(),
            run_id: "52143419443".to_owned(),
            built_at: "2026-12-27T17:26:29Z".to_owned(),
        };
        assert!(is_newer_release(&older, &manifest));
    }

    #[test]
    fn http_download_follows_redirect_reports_progress_and_verifies_sha256() {
        let payload = b"gravitation-binary-payload-v2.0.48".repeat(4096);
        let expected_sha = format!("{:x}", Sha256::digest(&payload));
        let (base, handle) = spawn_http_server(vec![
            (
                "302 Found".to_owned(),
                vec![("Location".to_owned(), "/asset/gravitation.msi".to_owned())],
                Vec::new(),
            ),
            (
                "200 OK".to_owned(),
                vec![(
                    "Content-Type".to_owned(),
                    "application/octet-stream".to_owned(),
                )],
                payload.clone(),
            ),
        ]);

        let tmp =
            std::env::temp_dir().join(format!("gravitation_dl_ok_{}.tmp", std::process::id()));
        let mut progress_seen = Vec::new();
        let bytes = download_and_verify_to_file(
            &format!("{base}/latest/gravitation.msi"),
            &expected_sha,
            payload.len() as u64,
            &tmp,
            true,
            |p| progress_seen.push(p),
        )
        .expect("verified download");
        handle.join().expect("server thread");

        assert_eq!(bytes, payload.len() as u64);
        assert!(progress_seen.last().copied().unwrap_or(0.0) >= 0.99);
        assert_eq!(std::fs::read(&tmp).expect("read tmp"), payload);
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn http_download_rejects_tampered_sha256_and_deletes_staging_file() {
        let payload = b"tampered-installer-bytes".to_vec();
        let (base, handle) = spawn_http_server(vec![("200 OK".to_owned(), Vec::new(), payload)]);
        let tmp =
            std::env::temp_dir().join(format!("gravitation_dl_tamper_{}.tmp", std::process::id()));
        let err = download_and_verify_to_file(
            &format!("{base}/asset.msi"),
            VALID_SHA,
            24,
            &tmp,
            true,
            |_| {},
        )
        .expect_err("must fail closed on SHA mismatch");
        handle.join().expect("server thread");

        assert!(err.contains("SHA-256"));
        assert!(!tmp.exists(), "tampered staging file must be deleted");
    }

    #[test]
    fn http_download_rejects_untrusted_redirect_host_and_http_downgrade() {
        let (base, handle) = spawn_http_server(vec![
            (
                "302 Found".to_owned(),
                vec![(
                    "Location".to_owned(),
                    "https://evil.example/x.msi".to_owned(),
                )],
                Vec::new(),
            ),
            (
                "302 Found".to_owned(),
                vec![("Location".to_owned(), "http://github.com/x.msi".to_owned())],
                Vec::new(),
            ),
        ]);
        let tmp =
            std::env::temp_dir().join(format!("gravitation_dl_redir_{}.tmp", std::process::id()));
        let err1 = download_and_verify_to_file(
            &format!("{base}/1.msi"),
            VALID_SHA,
            100,
            &tmp,
            true,
            |_| {},
        )
        .expect_err("must block untrusted host");
        assert!(err1.contains("untrusted host"));

        let err2 = download_and_verify_to_file(
            &format!("{base}/2.msi"),
            VALID_SHA,
            100,
            &tmp,
            true,
            |_| {},
        )
        .expect_err("must block http downgrade");
        assert!(err2.contains("non-HTTPS"));
        handle.join().expect("server thread");
        assert!(!tmp.exists());
    }

    #[test]
    fn apply_exe_update_files_swaps_and_verifies_sha256() {
        let dir = std::env::temp_dir().join(format!("gravitation_exe_swap_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let target = dir.join("gravitation.exe");
        let staged = dir.join("staged.exe");
        std::fs::write(&target, b"old-binary-v1").expect("write target");
        std::fs::write(&staged, b"new-binary-v2").expect("write staged");

        apply_exe_update_files(&staged, &target).expect("swap exe");
        assert_eq!(std::fs::read(&target).expect("read new"), b"new-binary-v2");
        assert!(!staged.exists());
        assert_eq!(
            std::fs::read(target.with_extension("exe.old")).expect("read backup"),
            b"old-binary-v1"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn persisted_update_error_roundtrip_reads_once_and_deletes() {
        let dir =
            std::env::temp_dir().join(format!("gravitation_err_roundtrip_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        write_last_update_error(&dir, "MSI installer exited with code 1603").expect("write err");
        assert_eq!(
            take_last_update_error(&dir).as_deref(),
            Some("MSI installer exited with code 1603")
        );
        assert_eq!(take_last_update_error(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn android_file_ipc_writes_commands_and_parses_all_phases_with_built_at() {
        let dir = std::env::temp_dir().join(format!(
            "gravitation_android_ipc_test_{}",
            std::process::id()
        ));
        let local = BuildIdentity {
            app_version: "2.0.24".to_owned(),
            commit_sha: "6f736f8".to_owned(),
            run_id: "50656758596".to_owned(),
            built_at: "2026-12-27T17:26:29Z".to_owned(),
        };
        write_android_update_command(&dir, "check", &local).expect("write check cmd");
        let raw = std::fs::read_to_string(dir.join("update_cmd.txt")).expect("read cmd");
        assert_eq!(raw, "check|2.0.24|6f736f8|50656758596|2026-12-27T17:26:29Z");
        let _ = std::fs::remove_dir_all(&dir);

        let avail = parse_android_update_status(
            r#"{"seq":2,"phase":"available","version":"2.0.30","shortSha":"abc1234","builtAt":"2026-12-27T18:00:00Z","sizeLabel":"18.2 MB","message":"Update v2.0.30 ready"}"#,
            1,
        )
        .expect("parse available");
        assert_eq!(avail.0, 2);
        assert!(matches!(
            &avail.1,
            UpdatePhase::Available {
                built_at,
                can_auto_install: true,
                ..
            } if built_at == "2026-12-27T18:00:00Z"
        ));
        assert_eq!(avail.2.as_deref(), Some("Update v2.0.30 ready"));
        assert!(
            parse_android_update_status(r#"{"seq":2,"phase":"upToDate"}"#, 2).is_none(),
            "stale seq must be ignored"
        );
        let dl = parse_android_update_status(
            r#"{"seq":3,"phase":"downloading","version":"2.0.30","progress":0.45}"#,
            2,
        )
        .expect("parse downloading");
        assert!(matches!(dl.1, UpdatePhase::Downloading { .. }));
    }

    #[test]
    fn msiexec_args_include_log_and_avoid_shell_interpreter() {
        let msi_path = Path::new(r"C:\Temp\Gravitation Update\Gravitation-Windows-x86_64.msi");
        let log_path = Path::new(r"C:\Temp\Gravitation Update\msi-update.log");
        let args = build_msiexec_args(msi_path, log_path);
        assert_eq!(args[0], "/i");
        assert_eq!(args[1], msi_path.to_string_lossy());
        assert_eq!(args[2], "/passive");
        assert_eq!(args[3], "/norestart");
        assert_eq!(args[4], "/l*v");
        assert_eq!(args[5], log_path.to_string_lossy());
        assert!(!args.iter().any(|arg| arg.contains("cmd.exe")));
    }

    #[test]
    fn sha256_verification_matches_and_detects_tampering() {
        let tmp = std::env::temp_dir().join(format!(
            "gravitation_updater_sha_test_{}.bin",
            std::process::id()
        ));
        std::fs::write(&tmp, b"gravitation-update-test").expect("write tmp");
        let expected = format!("{:x}", Sha256::digest(b"gravitation-update-test"));
        let actual = compute_file_sha256(&tmp).expect("hash file");
        let _ = std::fs::remove_file(&tmp);

        assert_eq!(actual, expected);
        assert!(is_valid_sha256_hex(&actual));
        assert_ne!(actual, VALID_SHA);
    }

    #[test]
    fn platform_selection_supports_chromebook_deb_and_android_apk() {
        let mut manifest = sample_manifest("2.0.30", "ddddddd4444444", Some("200"));
        manifest.artifacts.push(CloudArtifact {
            id: "chromebook-linux-deb".to_owned(),
            filename: "gravitation_2.0.0_amd64.deb".to_owned(),
            url: format!("{ALLOWED_DOWNLOAD_PREFIX}latest/gravitation_2.0.0_amd64.deb"),
            size_bytes: 16_000_000,
            sha256: VALID_SHA.to_owned(),
        });
        manifest.artifacts.push(CloudArtifact {
            id: "fire-android-apk".to_owned(),
            filename: "gravitation-fire-hd10-chromebook-native.apk".to_owned(),
            url: format!(
                "{ALLOWED_DOWNLOAD_PREFIX}latest/gravitation-fire-hd10-chromebook-native.apk"
            ),
            size_bytes: 18_000_000,
            sha256: VALID_SHA.to_owned(),
        });

        let deb = select_platform_update_artifact(
            &manifest,
            WindowsInstallKind::PortableExe,
            UpdateTargetPlatform::LinuxChromebook,
        )
        .expect("chromebook deb");
        assert_eq!(deb.artifact_id, "chromebook-linux-deb");

        let apk = select_platform_update_artifact(
            &manifest,
            WindowsInstallKind::PortableExe,
            UpdateTargetPlatform::AndroidFire,
        )
        .expect("android apk");
        assert_eq!(apk.artifact_id, "fire-android-apk");
    }
}
