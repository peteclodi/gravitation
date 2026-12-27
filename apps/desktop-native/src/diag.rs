//! Launch configuration, startup breadcrumb logger, panic backtraces, and Windows `MiniDump` writer.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use gravitation_render_wgpu::NativeQualityTier;

/// Explicit GPU backend selector (`--backend`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum BackendChoice {
    #[default]
    Auto,
    Dx12,
    Vulkan,
    Gl,
    Warp,
}

/// Detached Windows update helper mode executed in a copy of `gravitation.exe` after the parent exits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowsUpdateHelperMode {
    ApplyMsi {
        wait_pid: u32,
        msi_path: PathBuf,
        relaunch_exe: PathBuf,
    },
    ApplyExe {
        wait_pid: u32,
        staged_exe: PathBuf,
        target_exe: PathBuf,
    },
}

/// Parsed command-line options for diagnostics, smoke validation, and backend overrides.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LaunchConfig {
    pub smoke_test_frames: Option<u32>,
    pub tier_override: Option<NativeQualityTier>,
    pub backend_override: Option<BackendChoice>,
    pub log_path: Option<PathBuf>,
    pub dump_dir: Option<PathBuf>,
    pub write_diagnostic_dump: Option<PathBuf>,
    pub update_helper_mode: Option<WindowsUpdateHelperMode>,
}

impl LaunchConfig {
    pub fn parse_from_args<I: IntoIterator<Item = String>>(args: I) -> Self {
        let mut cfg = Self::default();
        let mut iter = args.into_iter();
        let _ = iter.next(); // program name
        while let Some(arg) = iter.next() {
            match arg.as_str() {
                "--smoke-test-frames" => {
                    if let Some(val) = iter.next().and_then(|s| s.parse::<u32>().ok()) {
                        cfg.smoke_test_frames = Some(val.max(1));
                    }
                }
                "--tier" => {
                    if let Some(val) = iter.next() {
                        cfg.tier_override = match val.to_ascii_lowercase().as_str() {
                            "ultra" | "3" => Some(NativeQualityTier::Ultra),
                            "high" | "2" => Some(NativeQualityTier::High),
                            "balanced" | "1" => Some(NativeQualityTier::Balanced),
                            _ => None,
                        };
                    }
                }
                "--backend" => {
                    if let Some(val) = iter.next() {
                        cfg.backend_override = match val.to_ascii_lowercase().as_str() {
                            "dx12" | "d3d12" => Some(BackendChoice::Dx12),
                            "vulkan" | "vk" => Some(BackendChoice::Vulkan),
                            "gl" | "opengl" => Some(BackendChoice::Gl),
                            "warp" | "software" => Some(BackendChoice::Warp),
                            "auto" => Some(BackendChoice::Auto),
                            _ => None,
                        };
                    }
                }
                "--log-path" => {
                    if let Some(val) = iter.next() {
                        cfg.log_path = Some(PathBuf::from(val));
                    }
                }
                "--dump-dir" => {
                    if let Some(val) = iter.next() {
                        cfg.dump_dir = Some(PathBuf::from(val));
                    }
                }
                "--write-diagnostic-dump" => {
                    if let Some(val) = iter.next() {
                        cfg.write_diagnostic_dump = Some(PathBuf::from(val));
                    }
                }
                "--apply-msi-update" => {
                    let wait_pid = iter.next().and_then(|s| s.parse::<u32>().ok());
                    let msi_path = iter.next().map(PathBuf::from);
                    let relaunch_exe = iter.next().map(PathBuf::from);
                    if let (Some(wait_pid), Some(msi_path), Some(relaunch_exe)) =
                        (wait_pid, msi_path, relaunch_exe)
                    {
                        cfg.update_helper_mode = Some(WindowsUpdateHelperMode::ApplyMsi {
                            wait_pid,
                            msi_path,
                            relaunch_exe,
                        });
                    }
                }
                "--apply-exe-update" => {
                    let wait_pid = iter.next().and_then(|s| s.parse::<u32>().ok());
                    let staged_exe = iter.next().map(PathBuf::from);
                    let target_exe = iter.next().map(PathBuf::from);
                    if let (Some(wait_pid), Some(staged_exe), Some(target_exe)) =
                        (wait_pid, staged_exe, target_exe)
                    {
                        cfg.update_helper_mode = Some(WindowsUpdateHelperMode::ApplyExe {
                            wait_pid,
                            staged_exe,
                            target_exe,
                        });
                    }
                }
                _ => {}
            }
        }
        cfg
    }
}

static LOG_FILE: OnceLock<Mutex<Option<(PathBuf, fs::File)>>> = OnceLock::new();
static LOG_PATH_VALUE: OnceLock<PathBuf> = OnceLock::new();
static DUMP_DIR_VALUE: OnceLock<PathBuf> = OnceLock::new();
static INTERACTIVE_DIALOGS: OnceLock<bool> = OnceLock::new();

pub fn default_log_path() -> PathBuf {
    if cfg!(target_os = "windows") {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local)
                .join("Gravitation")
                .join("gravitation.log");
        }
        std::env::temp_dir().join("gravitation.log")
    } else if let Some(xdg) = std::env::var_os("XDG_STATE_HOME") {
        PathBuf::from(xdg)
            .join("gravitation")
            .join("gravitation.log")
    } else if let Some(home) = std::env::var_os("HOME") {
        PathBuf::from(home)
            .join(".local")
            .join("state")
            .join("gravitation")
            .join("gravitation.log")
    } else {
        std::env::temp_dir().join("gravitation.log")
    }
}

pub fn default_dump_dir() -> PathBuf {
    if cfg!(target_os = "windows") {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local).join("Gravitation").join("dumps");
        }
        std::env::temp_dir().join("gravitation-dumps")
    } else {
        std::env::temp_dir().join("gravitation-dumps")
    }
}

/// Initialize the persistent breadcrumb log file (rotating the previous session's log
/// to `gravitation.prev.log`) and return its path.
pub fn init_logging(config: &LaunchConfig) -> PathBuf {
    let path = config.log_path.clone().unwrap_or_else(default_log_path);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if path.exists() {
        let prev_name = path.file_stem().map_or_else(
            || "gravitation.prev.log".to_owned(),
            |stem| format!("{}.prev.log", stem.to_string_lossy()),
        );
        let prev_path = path.with_file_name(prev_name);
        let _ = fs::rename(&path, &prev_path);
    }
    let file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&path)
        .ok();
    let _ = LOG_PATH_VALUE.set(path.clone());
    let _ = LOG_FILE.set(Mutex::new(file.map(|f| (path.clone(), f))));
    let built_at_display = if crate::updater::BUILD_BUILT_AT.trim().is_empty() {
        "local dev"
    } else {
        crate::updater::BUILD_BUILT_AT.trim()
    };
    log_info(&format!(
        "Gravitation v{} ({}) built={} starting (pid={}, log={})",
        crate::updater::BUILD_APP_VERSION,
        crate::updater::BUILD_COMMIT_SHA,
        built_at_display,
        std::process::id(),
        path.display()
    ));
    path
}

pub fn current_log_path() -> PathBuf {
    LOG_PATH_VALUE
        .get()
        .cloned()
        .unwrap_or_else(default_log_path)
}

pub fn current_dump_dir() -> PathBuf {
    DUMP_DIR_VALUE
        .get()
        .cloned()
        .unwrap_or_else(default_dump_dir)
}

pub fn log_info(msg: &str) {
    write_log_line("INFO", msg);
}

pub fn log_warn(msg: &str) {
    write_log_line("WARN", msg);
}

pub fn log_perf(msg: &str) {
    write_log_line("PERF", msg);
}

pub fn log_error(msg: &str) {
    write_log_line("ERROR", msg);
}

/// Open the OS file manager highlighting the active log file (or its parent directory).
pub fn open_log_folder() {
    let path = current_log_path();
    let parent = path
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer.exe")
            .arg(format!("/select,{}", path.display()))
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open")
            .args(["-R", &path.to_string_lossy()])
            .spawn();
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(&parent).spawn();
    }
    log_info(&format!(
        "Opened log folder: {} (active log: {})",
        parent.display(),
        path.display()
    ));
}

/// Per-frame timing snapshot fed into [`FramePerfTracker`].
#[derive(Debug, Clone)]
pub struct FramePerfSample {
    pub total_ms: f32,
    pub sim_ms: f32,
    pub hud_ms: f32,
    pub acquire_ms: f32,
    pub encode_ms: f32,
    pub submit_ms: f32,
    pub substeps: usize,
    pub draw_calls: u32,
    pub hi_bodies: u32,
    pub lo_bodies: u32,
    pub gpu_particles: usize,
    pub cpu_particles: usize,
    pub hdr_width: u32,
    pub hdr_height: u32,
    pub tier_label: &'static str,
    pub scenario_label: &'static str,
    pub days_per_second: f64,
}

const PERF_SUMMARY_INTERVAL_SEC: f32 = 2.0;
const SLOW_FRAME_THRESHOLD_MS: f32 = 80.0;
const SLOW_FRAME_COOLDOWN_SEC: f32 = 2.0;

/// Rolling window profiler emitting compact `[PERF]` summaries every 2s and
/// rate-limited `[WARN] SLOW_FRAME` alerts whenever any single frame spikes `>= 80 ms`.
#[derive(Debug, Default)]
pub struct FramePerfTracker {
    window_sec: f32,
    frames: u32,
    sum_total_ms: f32,
    max_total_ms: f32,
    sum_sim_ms: f32,
    sum_hud_ms: f32,
    sum_acquire_ms: f32,
    sum_encode_ms: f32,
    sum_submit_ms: f32,
    max_substeps: usize,
    slow_cooldown_sec: f32,
}

impl FramePerfTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record one completed frame. Returns `(slow_frame_warning, periodic_summary)`.
    pub fn record(&mut self, sample: &FramePerfSample) -> (Option<String>, Option<String>) {
        let dt_sec = (sample.total_ms * 0.001).clamp(0.0, 10.0);
        self.slow_cooldown_sec = (self.slow_cooldown_sec - dt_sec).max(0.0);

        let slow_msg = if sample.total_ms >= SLOW_FRAME_THRESHOLD_MS
            && self.slow_cooldown_sec <= 0.0
        {
            self.slow_cooldown_sec = SLOW_FRAME_COOLDOWN_SEC;
            Some(format!(
                "SLOW_FRAME total={:.1}ms sim={:.2}ms(sub={}) hud={:.2}ms acq={:.2}ms enc={:.2}ms sub={:.2}ms draws={} bodies={}hi/{}lo pt={}/{} hdr={}x{} tier='{}' scene='{}' warp={:.2}d/s",
                sample.total_ms,
                sample.sim_ms,
                sample.substeps,
                sample.hud_ms,
                sample.acquire_ms,
                sample.encode_ms,
                sample.submit_ms,
                sample.draw_calls,
                sample.hi_bodies,
                sample.lo_bodies,
                sample.gpu_particles,
                sample.cpu_particles,
                sample.hdr_width,
                sample.hdr_height,
                sample.tier_label,
                sample.scenario_label,
                sample.days_per_second,
            ))
        } else {
            None
        };

        self.window_sec += dt_sec;
        self.frames = self.frames.saturating_add(1);
        self.sum_total_ms += sample.total_ms;
        self.max_total_ms = self.max_total_ms.max(sample.total_ms);
        self.sum_sim_ms += sample.sim_ms;
        self.sum_hud_ms += sample.hud_ms;
        self.sum_acquire_ms += sample.acquire_ms;
        self.sum_encode_ms += sample.encode_ms;
        self.sum_submit_ms += sample.submit_ms;
        self.max_substeps = self.max_substeps.max(sample.substeps);

        let summary_msg = if self.window_sec >= PERF_SUMMARY_INTERVAL_SEC && self.frames > 0 {
            let inv = 1.0 / self.frames as f32;
            let avg_ms = self.sum_total_ms * inv;
            let fps = if avg_ms > 0.05 { 1000.0 / avg_ms } else { 0.0 };
            let msg = format!(
                "fps={fps:.1} avg={avg_ms:.1}ms max={:.1}ms sim={:.2}ms(max_sub={}) hud={:.2}ms acq={:.2}ms enc={:.2}ms sub={:.2}ms draws={} bodies={}hi/{}lo pt={}/{} hdr={}x{} tier='{}' scene='{}'",
                self.max_total_ms,
                self.sum_sim_ms * inv,
                self.max_substeps,
                self.sum_hud_ms * inv,
                self.sum_acquire_ms * inv,
                self.sum_encode_ms * inv,
                self.sum_submit_ms * inv,
                sample.draw_calls,
                sample.hi_bodies,
                sample.lo_bodies,
                sample.gpu_particles,
                sample.cpu_particles,
                sample.hdr_width,
                sample.hdr_height,
                sample.tier_label,
                sample.scenario_label,
            );
            self.window_sec = 0.0;
            self.frames = 0;
            self.sum_total_ms = 0.0;
            self.max_total_ms = 0.0;
            self.sum_sim_ms = 0.0;
            self.sum_hud_ms = 0.0;
            self.sum_acquire_ms = 0.0;
            self.sum_encode_ms = 0.0;
            self.sum_submit_ms = 0.0;
            self.max_substeps = 0;
            Some(msg)
        } else {
            None
        };

        (slow_msg, summary_msg)
    }
}

fn write_log_line(level: &str, msg: &str) {
    let ts_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let line = format!("[{ts_ms}] [{level}] {msg}\n");
    let _ = std::io::stderr().write_all(line.as_bytes());
    if let Some(mtx) = LOG_FILE.get() {
        if let Ok(mut guard) = mtx.lock() {
            if let Some((_, file)) = guard.as_mut() {
                let _ = file.write_all(line.as_bytes());
                let _ = file.flush();
            }
        }
    }
}

/// Install Rust panic hook (full backtrace + minidump) and Windows SEH unhandled exception filter.
pub fn install_crash_handlers(dump_dir: PathBuf, interactive_dialogs: bool) {
    let _ = DUMP_DIR_VALUE.set(dump_dir.clone());
    let _ = INTERACTIVE_DIALOGS.set(interactive_dialogs);

    std::panic::set_hook(Box::new(move |info| {
        let bt = std::backtrace::Backtrace::force_capture();
        let loc = info
            .location()
            .map_or_else(|| "unknown".to_owned(), ToString::to_string);
        let msg = format!("PANIC at {loc}: {info}\nBacktrace:\n{bt}");
        log_error(&msg);

        let dump_note = match write_minidump_to_dir(&dump_dir, "panic") {
            Ok(p) => format!("\nMiniDump: {}", p.display()),
            Err(e) => format!("\nMiniDump skipped: {e}"),
        };
        if interactive_dialogs {
            let log_note = LOG_PATH_VALUE
                .get()
                .map_or_else(String::new, |p| format!("\nLog: {}", p.display()));
            show_fatal_error(
                "Gravitation — Unexpected Error",
                &format!(
                    "Gravitation encountered a fatal error at {loc}.\n{info}{log_note}{dump_note}"
                ),
                true,
            );
        }
    }));

    #[cfg(windows)]
    install_windows_seh_filter();
}

pub fn write_minidump_to_dir(dir: &Path, prefix: &str) -> Result<PathBuf, String> {
    fs::create_dir_all(dir).map_err(|e| format!("create dump dir failed: {e}"))?;
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let path = dir.join(format!("{prefix}-{}-{ts}.dmp", std::process::id()));
    write_minidump_file(&path)?;
    Ok(path)
}

#[cfg(windows)]
#[allow(unsafe_code)]
pub fn write_minidump_file(path: &Path) -> Result<(), String> {
    use std::os::windows::io::AsRawHandle;

    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::System::Diagnostics::Debug::{
        MiniDumpNormal, MiniDumpWithIndirectlyReferencedMemory, MiniDumpWriteDump,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId};

    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let file = fs::File::create(path).map_err(|e| format!("create dump file failed: {e}"))?;
    let handle = file.as_raw_handle() as HANDLE;
    // SAFETY: `GetCurrentProcess` returns a pseudo-handle valid for the calling process,
    // `handle` is an open writable file handle owned by `file` for the duration of this call,
    // and optional exception/user/callback pointers are null as allowed by Win32 `MiniDumpWriteDump`.
    let ok = unsafe {
        MiniDumpWriteDump(
            GetCurrentProcess(),
            GetCurrentProcessId(),
            handle,
            MiniDumpNormal | MiniDumpWithIndirectlyReferencedMemory,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    if ok == 0 {
        return Err(format!(
            "MiniDumpWriteDump failed with OS error {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn write_minidump_file(_path: &Path) -> Result<(), String> {
    Err("minidumps are only supported on Windows".to_owned())
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn install_windows_seh_filter() {
    use windows_sys::Win32::System::Diagnostics::Debug::SetUnhandledExceptionFilter;
    // SAFETY: `seh_exception_filter` has the exact `LPTOP_LEVEL_EXCEPTION_FILTER` ABI and
    // delegates to `MiniDumpWriteDump` before returning `EXCEPTION_CONTINUE_SEARCH`.
    unsafe {
        let _ = SetUnhandledExceptionFilter(Some(seh_exception_filter));
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
unsafe extern "system" fn seh_exception_filter(
    exception_pointers: *const windows_sys::Win32::System::Diagnostics::Debug::EXCEPTION_POINTERS,
) -> i32 {
    use std::os::windows::io::AsRawHandle;

    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::System::Diagnostics::Debug::{
        MiniDumpNormal, MiniDumpWithIndirectlyReferencedMemory, MiniDumpWriteDump,
        EXCEPTION_CONTINUE_SEARCH, MINIDUMP_EXCEPTION_INFORMATION,
    };
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId,
    };

    if let Some(dir) = DUMP_DIR_VALUE.get() {
        let _ = fs::create_dir_all(dir);
        let path = dir.join(format!("crash-{}.dmp", GetCurrentProcessId()));
        if let Ok(file) = fs::File::create(&path) {
            let exc_info = MINIDUMP_EXCEPTION_INFORMATION {
                ThreadId: GetCurrentThreadId(),
                ExceptionPointers: exception_pointers.cast_mut(),
                ClientPointers: 0,
            };
            let _ = MiniDumpWriteDump(
                GetCurrentProcess(),
                GetCurrentProcessId(),
                file.as_raw_handle() as HANDLE,
                MiniDumpNormal | MiniDumpWithIndirectlyReferencedMemory,
                &exc_info,
                std::ptr::null(),
                std::ptr::null(),
            );
            log_error(&format!(
                "Unhandled Windows SEH exception captured -> {}",
                path.display()
            ));
        }
    }
    EXCEPTION_CONTINUE_SEARCH
}

/// Log a fatal startup error and optionally display a native Windows error dialog.
pub fn show_fatal_error(title: &str, message: &str, interactive_dialogs: bool) {
    log_error(&format!("{title}: {message}"));
    #[cfg(windows)]
    if interactive_dialogs {
        show_windows_message_box(title, message);
    }
    #[cfg(not(windows))]
    let _ = interactive_dialogs;
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn show_windows_message_box(title: &str, message: &str) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

    let wide_title: Vec<u16> = OsStr::new(title)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let wide_msg: Vec<u16> = OsStr::new(message)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: Both pointers are valid null-terminated UTF-16 buffers that outlive the call.
    unsafe {
        let _ = MessageBoxW(
            std::ptr::null_mut(),
            wide_msg.as_ptr(),
            wide_title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_config_parses_all_flags() {
        let args = vec![
            "gravitation.exe",
            "--smoke-test-frames",
            "20",
            "--tier",
            "ultra",
            "--backend",
            "warp",
            "--log-path",
            "out/smoke.log",
            "--dump-dir",
            "out/dumps",
            "--write-diagnostic-dump",
            "out/self.dmp",
        ]
        .into_iter()
        .map(str::to_owned);

        let cfg = LaunchConfig::parse_from_args(args);
        assert_eq!(cfg.smoke_test_frames, Some(20));
        assert_eq!(cfg.tier_override, Some(NativeQualityTier::Ultra));
        assert_eq!(cfg.backend_override, Some(BackendChoice::Warp));
        assert_eq!(cfg.log_path, Some(PathBuf::from("out/smoke.log")));
        assert_eq!(cfg.dump_dir, Some(PathBuf::from("out/dumps")));
        assert_eq!(
            cfg.write_diagnostic_dump,
            Some(PathBuf::from("out/self.dmp"))
        );

        let msi_helper_cfg = LaunchConfig::parse_from_args(
            [
                "gravitation",
                "--apply-msi-update",
                "4242",
                "updates/Gravitation-Windows-x86_64.msi",
                "Programs/Gravitation/gravitation.exe",
            ]
            .into_iter()
            .map(str::to_owned),
        );
        assert_eq!(
            msi_helper_cfg.update_helper_mode,
            Some(WindowsUpdateHelperMode::ApplyMsi {
                wait_pid: 4242,
                msi_path: PathBuf::from("updates/Gravitation-Windows-x86_64.msi"),
                relaunch_exe: PathBuf::from("Programs/Gravitation/gravitation.exe"),
            })
        );

        let exe_helper_cfg = LaunchConfig::parse_from_args(
            [
                "gravitation",
                "--apply-exe-update",
                "9001",
                "updates/staging.exe",
                "Downloads/gravitation.exe",
            ]
            .into_iter()
            .map(str::to_owned),
        );
        assert_eq!(
            exe_helper_cfg.update_helper_mode,
            Some(WindowsUpdateHelperMode::ApplyExe {
                wait_pid: 9001,
                staged_exe: PathBuf::from("updates/staging.exe"),
                target_exe: PathBuf::from("Downloads/gravitation.exe"),
            })
        );
    }

    #[test]
    fn frame_perf_tracker_emits_periodic_summary_and_rate_limited_slow_warning() {
        let mut tracker = FramePerfTracker::new();
        let make = |total_ms: f32| FramePerfSample {
            total_ms,
            sim_ms: 1.5,
            hud_ms: 0.6,
            acquire_ms: 0.4,
            encode_ms: 1.2,
            submit_ms: 0.8,
            substeps: 4,
            draw_calls: 12,
            hi_bodies: 5,
            lo_bodies: 10,
            gpu_particles: 0,
            cpu_particles: 2820,
            hdr_width: 1296,
            hdr_height: 810,
            tier_label: "High (Tier 2)",
            scenario_label: "Our Solar System",
            days_per_second: 12.0,
        };

        let (slow1, sum1) = tracker.record(&make(120.0));
        assert!(slow1.as_deref().is_some_and(|s| s.contains("SLOW_FRAME")));
        assert!(sum1.is_none());

        // Second spike inside 2s cooldown must be suppressed.
        let (slow2, _) = tracker.record(&make(110.0));
        assert!(slow2.is_none());

        let mut saw_summary = false;
        for _ in 0..4 {
            let (_, sum) = tracker.record(&make(500.0));
            if let Some(line) = sum {
                assert!(line.contains("fps="));
                assert!(line.contains("bodies=5hi/10lo"));
                saw_summary = true;
            }
        }
        assert!(saw_summary);
    }
}
