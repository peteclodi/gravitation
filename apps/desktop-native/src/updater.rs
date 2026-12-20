//! Secure, non-blocking cloud auto-updater ("auto-cabbing") for native desktop builds.
//!
//! Security invariants:
//! - Manifest fetched strictly over HTTPS from [`CLOUD_MANIFEST_URL`].
//! - Download URLs validated against [`ALLOWED_DOWNLOAD_PREFIX`].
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
use std::sync::mpsc::Sender;
#[cfg(not(target_os = "android"))]
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Embedded build version (set by `build.rs` in CI to `2.0.<run_number>`).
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
/// Public web downloads page URL (used as fallback on non-Windows platforms).
pub const WEB_DOWNLOADS_PAGE_URL: &str = "https://gravitation-8f550.web.app/downloads";
/// Hard upper bound for any downloaded installer or executable (150 MiB).
pub const MAX_UPDATE_BYTES: u64 = 150 * 1024 * 1024;

/// Local binary identity compiled into the running executable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildIdentity {
    pub app_version: String,
    pub commit_sha: String,
    pub run_id: String,
}

impl BuildIdentity {
    pub fn current() -> Self {
        Self {
            app_version: BUILD_APP_VERSION.to_owned(),
            commit_sha: BUILD_COMMIT_SHA.to_owned(),
            run_id: BUILD_RUN_ID.to_owned(),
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
        Self {
            local: BuildIdentity::current(),
            phase: UpdatePhase::Idle,
            available: None,
            receiver: None,
            pending_toast: None,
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

/// Remove stale backup `.exe.old` and aborted staging files from prior Windows updates.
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
        "{cmd}|{}|{}|{}",
        local.app_version.trim(),
        local.commit_sha.trim(),
        local.run_id.trim()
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
fn run_update_check(local: &BuildIdentity, tx: &Sender<UpdaterEvent>) {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(20))
        .build();
    let cache_bust = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let url = format!("{CLOUD_MANIFEST_URL}?t={cache_bust}");

    let response = match agent.get(&url).call() {
        Ok(resp) => resp,
        Err(err) => {
            let _ = tx.send(UpdaterEvent::Failed(format!(
                "manifest fetch failed: {err}"
            )));
            return;
        }
    };
    let body = match response.into_string() {
        Ok(text) => text,
        Err(err) => {
            let _ = tx.send(UpdaterEvent::Failed(format!("manifest read failed: {err}")));
            return;
        }
    };
    let manifest: CloudManifest = match serde_json::from_str(&body) {
        Ok(parsed) => parsed,
        Err(err) => {
            let _ = tx.send(UpdaterEvent::Failed(format!(
                "manifest parse failed: {err}"
            )));
            return;
        }
    };

    if !is_newer_release(local, &manifest) {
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
        let _ = tx.send(UpdaterEvent::UpdateFound(update));
    } else {
        let _ = tx.send(UpdaterEvent::Failed(
            "no valid update package found in manifest".to_owned(),
        ));
    }
}

#[cfg(all(not(windows), not(target_os = "android")))]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn download_and_verify_linux_deb(
    update: &AvailableUpdate,
    tx: &Sender<UpdaterEvent>,
) -> Result<(), String> {
    use std::io::Write;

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

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(60))
        .build();
    let response = agent
        .get(&update.url)
        .call()
        .map_err(|err| format!("download failed: {err}"))?;
    let mut reader = response.into_reader();
    let mut out_file =
        File::create(&tmp_path).map_err(|err| format!("failed to create temp file: {err}"))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0_u8; 64 * 1024].into_boxed_slice();
    let mut downloaded: u64 = 0;
    let mut last_pct_reported: u32 = 0;

    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|err| format!("download stream error: {err}"))?;
        if n == 0 {
            break;
        }
        downloaded = downloaded.saturating_add(n as u64);
        if downloaded > MAX_UPDATE_BYTES {
            drop(out_file);
            let _ = std::fs::remove_file(&tmp_path);
            return Err("downloaded update exceeded maximum allowed size".to_owned());
        }
        hasher.update(&buf[..n]);
        out_file
            .write_all(&buf[..n])
            .map_err(|err| format!("failed to write update: {err}"))?;
        let progress = (downloaded as f32 / update.size_bytes.max(1) as f32).clamp(0.0, 1.0);
        let pct = (progress * 100.0) as u32;
        if pct >= last_pct_reported.saturating_add(2) || pct == 100 {
            last_pct_reported = pct;
            let _ = tx.send(UpdaterEvent::Downloading {
                version: update.version.clone(),
                progress,
            });
        }
    }
    out_file
        .flush()
        .map_err(|err| format!("failed to flush update: {err}"))?;
    drop(out_file);

    let computed_sha = format!("{:x}", hasher.finalize());
    if !computed_sha.eq_ignore_ascii_case(&update.sha256) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err("SHA-256 verification failed — deleted downloaded file".to_owned());
    }

    std::fs::rename(&tmp_path, &final_path)
        .map_err(|err| format!("failed to save .deb in ~/Downloads: {err}"))?;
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
fn has_unsafe_cmd_chars(path: &Path) -> bool {
    let raw = path.to_string_lossy();
    raw.chars().any(|c| {
        matches!(
            c,
            '"' | '&' | '|' | '<' | '>' | '^' | '%' | '!' | '\r' | '\n'
        )
    })
}

#[cfg(windows)]
fn download_and_apply_windows(
    update: &AvailableUpdate,
    tx: &Sender<UpdaterEvent>,
) -> Result<(), String> {
    use std::io::Write;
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

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(60))
        .build();
    let response = agent
        .get(&update.url)
        .call()
        .map_err(|err| format!("download failed: {err}"))?;

    let mut reader = response.into_reader();
    let mut out_file =
        File::create(&staging_path).map_err(|err| format!("failed to stage update: {err}"))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0_u8; 64 * 1024].into_boxed_slice();
    let mut downloaded: u64 = 0;
    let mut last_pct_reported: u32 = 0;

    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|err| format!("download stream error: {err}"))?;
        if n == 0 {
            break;
        }
        downloaded = downloaded.saturating_add(n as u64);
        if downloaded > MAX_UPDATE_BYTES {
            drop(out_file);
            let _ = std::fs::remove_file(&staging_path);
            return Err("downloaded update exceeded maximum allowed size".to_owned());
        }
        hasher.update(&buf[..n]);
        out_file
            .write_all(&buf[..n])
            .map_err(|err| format!("failed to write staged update: {err}"))?;

        let progress = (downloaded as f32 / update.size_bytes.max(1) as f32).clamp(0.0, 1.0);
        let pct = (progress * 100.0) as u32;
        if pct >= last_pct_reported.saturating_add(2) || pct == 100 {
            last_pct_reported = pct;
            let _ = tx.send(UpdaterEvent::Downloading {
                version: update.version.clone(),
                progress,
            });
        }
    }
    out_file
        .flush()
        .map_err(|err| format!("failed to flush staged update: {err}"))?;
    drop(out_file);

    let computed_sha = format!("{:x}", hasher.finalize());
    if !computed_sha.eq_ignore_ascii_case(&update.sha256) {
        let _ = std::fs::remove_file(&staging_path);
        return Err("SHA-256 integrity verification failed — update aborted".to_owned());
    }

    let _ = tx.send(UpdaterEvent::Installing {
        version: update.version.clone(),
    });

    let current_exe =
        std::env::current_exe().map_err(|err| format!("failed to resolve current exe: {err}"))?;

    if update.artifact_id == "windows-exe" {
        let backup_exe = current_exe.with_extension("exe.old");
        if backup_exe.exists() {
            let _ = std::fs::remove_file(&backup_exe);
        }
        std::fs::rename(&current_exe, &backup_exe)
            .map_err(|err| format!("failed to prepare executable swap: {err}"))?;

        let move_res = std::fs::rename(&staging_path, &current_exe).or_else(|_| {
            std::fs::copy(&staging_path, &current_exe)
                .map(|_| ())
                .and_then(|()| std::fs::remove_file(&staging_path))
        });
        if let Err(err) = move_res {
            let _ = std::fs::rename(&backup_exe, &current_exe);
            return Err(format!("failed to install updated executable: {err}"));
        }

        Command::new(&current_exe)
            .creation_flags(CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS)
            .spawn()
            .map_err(|err| format!("updated, but failed to relaunch: {err}"))?;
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

        if has_unsafe_cmd_chars(&staged_msi) || has_unsafe_cmd_chars(&current_exe) {
            return Err("unsupported characters in local install path for MSI helper".to_owned());
        }

        let cmd_path = canonical_dir.join("apply-update.cmd");
        let script = format!(
            "@echo off\r\ntimeout /t 2 /nobreak >nul\r\nmsiexec.exe /i \"{}\" /passive /norestart\r\nif exist \"{}\" start \"\" \"{}\"\r\n",
            staged_msi.display(),
            current_exe.display(),
            current_exe.display()
        );
        std::fs::write(&cmd_path, script)
            .map_err(|err| format!("failed to write MSI update helper: {err}"))?;

        Command::new("cmd.exe")
            .args(["/C", &cmd_path.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP)
            .spawn()
            .map_err(|err| format!("failed to launch MSI updater: {err}"))?;
    }

    let _ = tx.send(UpdaterEvent::ReadyToExit);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_SHA: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn sample_manifest(version: &str, sha: &str, run_id: Option<&str>) -> CloudManifest {
        CloudManifest {
            schema_version: 1,
            app_version: version.to_owned(),
            commit_sha: sha.to_owned(),
            short_sha: sha.chars().take(7).collect(),
            built_at: "2026-12-20T16:00:00Z".to_owned(),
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
    fn semver_and_release_comparison_detects_newer_builds() {
        let local = BuildIdentity {
            app_version: "2.0.18".to_owned(),
            commit_sha: "aaaaaaa1111111".to_owned(),
            run_id: "50643472751".to_owned(),
        };
        assert!(is_newer_release(
            &local,
            &sample_manifest("2.0.19", "bbbbbbb2222222", Some("50643472752"))
        ));
        assert!(is_newer_release(
            &local,
            &sample_manifest("2.0.18", "bbbbbbb2222222", Some("50643472759"))
        ));
        assert!(is_newer_release(
            &local,
            &sample_manifest("2.0.18", "bbbbbbb2222222", Some("50643472751"))
        ));
        assert!(!is_newer_release(
            &local,
            &sample_manifest("2.0.18", "aaaaaaa1111111", Some("50643472751"))
        ));
        assert!(!is_newer_release(
            &local,
            &sample_manifest("2.0.17", "bbbbbbb2222222", Some("50643472799"))
        ));

        let dev_local = BuildIdentity {
            app_version: "2.0.0-dev".to_owned(),
            commit_sha: "dev".to_owned(),
            run_id: String::new(),
        };
        assert!(is_newer_release(
            &dev_local,
            &sample_manifest("2.0.19", "bbbbbbb2222222", Some("50643472752"))
        ));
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
            r"C:\Users\pete\AppData\Local\Programs\Gravitation\gravitation.exe",
        ));
        assert_eq!(msi_kind, WindowsInstallKind::PerUserMsi);
        let msi_update = select_update_artifact(&manifest, msi_kind).expect("msi update");
        assert_eq!(msi_update.artifact_id, "windows-msi");

        let portable_kind =
            detect_windows_install_kind(Path::new(r"C:\Users\pete\Downloads\gravitation.exe"));
        assert_eq!(portable_kind, WindowsInstallKind::PortableExe);
        let exe_update = select_update_artifact(&manifest, portable_kind).expect("exe update");
        assert_eq!(exe_update.artifact_id, "windows-exe");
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

    #[test]
    fn android_file_ipc_writes_commands_and_parses_all_phases() {
        let dir = std::env::temp_dir().join(format!(
            "gravitation_android_ipc_test_{}",
            std::process::id()
        ));
        let local = BuildIdentity {
            app_version: "2.0.24".to_owned(),
            commit_sha: "6f736f8".to_owned(),
            run_id: "50656758596".to_owned(),
        };
        write_android_update_command(&dir, "check", &local).expect("write check cmd");
        let raw = std::fs::read_to_string(dir.join("update_cmd.txt")).expect("read cmd");
        assert_eq!(raw, "check|2.0.24|6f736f8|50656758596");
        let _ = std::fs::remove_dir_all(&dir);

        let avail = parse_android_update_status(
            r#"{"seq":2,"phase":"available","version":"2.0.30","shortSha":"abc1234","sizeLabel":"18.2 MB","message":"Update v2.0.30 ready"}"#,
            1,
        )
        .expect("parse available");
        assert_eq!(avail.0, 2);
        assert!(matches!(
            avail.1,
            UpdatePhase::Available {
                can_auto_install: true,
                ..
            }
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
}
