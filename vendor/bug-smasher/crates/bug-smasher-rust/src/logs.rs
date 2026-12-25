//! Thread-safe bounded log ring buffer, safe log-file tail reader, and minidump reader.

use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::redaction::{redact_attributes, redact_pii};
use crate::types::{AppLogEntry, AttributeValue, LogLevel, MAX_ARTIFACT_BYTES};

/// Magic 4-byte header of a Windows/Breakpad/Crashpad minidump file (`MDMP`).
pub const MINIDUMP_MAGIC: [u8; 4] = [0x4d, 0x44, 0x4d, 0x50];

/// Errors returned when safely reading log files or minidump attachments from disk.
#[derive(Debug)]
pub enum LogFileError {
    /// Path is empty, contains `..` traversal components, or is otherwise unsafe.
    UnsafePath(String),
    /// Target path does not refer to a regular file.
    NotAFile(String),
    /// File exceeds the configured or global artifact byte limit.
    FileTooLarge {
        /// Actual file size in bytes.
        actual_bytes: u64,
        /// Maximum allowed bytes.
        max_bytes: usize,
    },
    /// File does not start with the required `MDMP` minidump magic header.
    InvalidMinidumpMagic,
    /// Underlying filesystem I/O error.
    Io(std::io::Error),
}

impl fmt::Display for LogFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsafePath(msg) => write!(f, "unsafe attachment path: {msg}"),
            Self::NotAFile(path) => write!(f, "attachment path is not a regular file: {path}"),
            Self::FileTooLarge {
                actual_bytes,
                max_bytes,
            } => write!(
                f,
                "attachment size ({actual_bytes} bytes) exceeds limit ({max_bytes} bytes)"
            ),
            Self::InvalidMinidumpMagic => {
                f.write_str("file does not begin with required MDMP minidump magic bytes")
            }
            Self::Io(err) => write!(f, "attachment I/O error: {err}"),
        }
    }
}

impl std::error::Error for LogFileError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<std::io::Error> for LogFileError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

/// Thread-safe, bounded FIFO ring buffer of [`AppLogEntry`] items.
///
/// Automatically redacts PII from pushed entries and recovers cleanly from mutex
/// poisoning so crash/panic reporting continues working after another thread panics.
#[derive(Debug, Clone)]
pub struct LogRingBuffer {
    entries: Arc<Mutex<VecDeque<AppLogEntry>>>,
    max_entries: usize,
}

impl LogRingBuffer {
    /// Creates a new ring buffer holding at most `max_entries` entries (clamped to `>= 1`).
    pub fn new(max_entries: usize) -> Self {
        let cap = max_entries.clamp(1, 5000);
        Self {
            entries: Arc::new(Mutex::new(VecDeque::with_capacity(cap.min(256)))),
            max_entries: cap,
        }
    }

    /// Maximum number of log entries retained before the oldest entry is evicted.
    pub fn capacity(&self) -> usize {
        self.max_entries
    }

    /// Pushes a structured log entry after applying PII redaction.
    pub fn push(&self, mut entry: AppLogEntry) {
        entry.message = redact_pii(&entry.message);
        entry.stack = entry.stack.as_deref().map(redact_pii);
        entry.attributes = entry.attributes.as_ref().map(redact_attributes);
        let mut guard = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        while guard.len() >= self.max_entries {
            guard.pop_front();
        }
        guard.push_back(entry);
    }

    /// Appends a log entry stamped with the current UTC time.
    pub fn log(&self, level: LogLevel, source: impl Into<String>, message: impl Into<String>) {
        self.log_with_details(level, source, message, None, None);
    }

    /// Appends a log entry with optional stack trace and structured attributes.
    pub fn log_with_details(
        &self,
        level: LogLevel,
        source: impl Into<String>,
        message: impl Into<String>,
        stack: Option<String>,
        attributes: Option<BTreeMap<String, AttributeValue>>,
    ) {
        self.push(AppLogEntry {
            timestamp: now_utc_iso8601(),
            level,
            source: truncate_chars(&source.into(), 128),
            message: truncate_chars(&message.into(), 16_384),
            stack: stack.map(|s| truncate_chars(&s, 32_768)),
            attributes,
        });
    }

    /// Returns a point-in-time chronological clone of all buffered entries.
    pub fn snapshot(&self) -> Vec<AppLogEntry> {
        let guard = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.iter().cloned().collect()
    }

    /// Returns the current number of buffered entries.
    pub fn len(&self) -> usize {
        let guard = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.len()
    }

    /// Returns `true` if no entries are currently buffered.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Clears all buffered log entries.
    pub fn clear(&self) {
        let mut guard = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.clear();
    }
}

/// Validates that a filesystem path does not contain traversal components (`..`) or null bytes.
fn validate_safe_file_path(path: &Path) -> Result<(), LogFileError> {
    if path.as_os_str().is_empty() {
        return Err(LogFileError::UnsafePath("path is empty".to_owned()));
    }
    if path.to_string_lossy().contains('\0') {
        return Err(LogFileError::UnsafePath(
            "path contains null byte".to_owned(),
        ));
    }
    for component in path.components() {
        if matches!(component, Component::ParentDir) {
            return Err(LogFileError::UnsafePath(
                "path must not contain '..' traversal segments".to_owned(),
            ));
        }
    }
    let metadata = fs::metadata(path)?;
    if !metadata.is_file() {
        return Err(LogFileError::NotAFile(path.display().to_string()));
    }
    Ok(())
}

/// Safely reads the trailing `max_bytes` of a UTF-8 (lossy) log file and redacts PII.
///
/// Rejects paths containing `..` parent traversal segments or non-regular files.
/// Caps reads at [`MAX_ARTIFACT_BYTES`] to prevent memory exhaustion.
pub fn read_log_file_tail(path: &Path, max_bytes: usize) -> Result<String, LogFileError> {
    validate_safe_file_path(path)?;
    let limit = max_bytes.min(MAX_ARTIFACT_BYTES);
    if limit == 0 {
        return Ok(String::new());
    }

    let mut file = File::open(path)?;
    let file_len = file.metadata()?.len();
    let limit_u64 = u64::try_from(limit).unwrap_or(u64::MAX);
    let start_offset = file_len.saturating_sub(limit_u64);
    file.seek(SeekFrom::Start(start_offset))?;

    let mut buf = Vec::with_capacity(usize::try_from(file_len - start_offset).unwrap_or(limit));
    file.take(limit_u64).read_to_end(&mut buf)?;

    let text = String::from_utf8_lossy(&buf);
    Ok(redact_pii(&text))
}

/// Safely reads a crash minidump file and verifies its `MDMP` magic header.
///
/// Rejects paths containing `..`, non-regular files, files larger than `max_bytes`
/// (capped at [`MAX_ARTIFACT_BYTES`]), and files that do not start with `MDMP`.
pub fn read_minidump_attachment(path: &Path, max_bytes: usize) -> Result<Vec<u8>, LogFileError> {
    validate_safe_file_path(path)?;
    let limit = max_bytes.min(MAX_ARTIFACT_BYTES);

    let file = File::open(path)?;
    let actual_bytes = file.metadata()?.len();
    let limit_u64 = u64::try_from(limit).unwrap_or(u64::MAX);
    if actual_bytes > limit_u64 {
        return Err(LogFileError::FileTooLarge {
            actual_bytes,
            max_bytes: limit,
        });
    }
    if actual_bytes < 4 {
        return Err(LogFileError::InvalidMinidumpMagic);
    }

    let capacity = usize::try_from(actual_bytes).unwrap_or(0);
    let mut bytes = Vec::with_capacity(capacity);
    file.take(limit_u64).read_to_end(&mut bytes)?;

    if bytes.len() < 4 || bytes[..4] != MINIDUMP_MAGIC {
        return Err(LogFileError::InvalidMinidumpMagic);
    }
    Ok(bytes)
}

/// Formats the current system time as an RFC 3339 UTC timestamp (`YYYY-MM-DDTHH:MM:SS.mmmZ`).
pub fn now_utc_iso8601() -> String {
    format_utc_timestamp(SystemTime::now())
}

/// Formats an arbitrary [`SystemTime`] as an RFC 3339 UTC timestamp without external date crates.
pub fn format_utc_timestamp(time: SystemTime) -> String {
    let duration = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    let total_secs = duration.as_secs();
    let millis = duration.subsec_millis();

    let days_since_epoch = total_secs / 86_400;
    let secs_of_day = total_secs % 86_400;
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;

    let (year, month, day) = civil_from_days(i64::try_from(days_since_epoch).unwrap_or(0));
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

/// Howard Hinnant's civil-from-days conversion from days since 1970-01-01 to `(year, month, day)`.
fn civil_from_days(days_since_unix_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_unix_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = u64::try_from(z - era * 146_097).unwrap_or(0);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = i64::try_from(yoe).unwrap_or(0) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    let month = u32::try_from(m).unwrap_or(1);
    let day = u32::try_from(d).unwrap_or(1);
    (year, month, day)
}

pub(crate) fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    text.chars().take(max_chars).collect()
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::time::Duration;

    use super::*;

    fn temp_file_path(name: &str) -> std::path::PathBuf {
        let mut path = std::env::temp_dir();
        let pid = std::process::id();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        path.push(format!("bug_smasher_rust_test_{pid}_{nanos}_{name}"));
        path
    }

    #[test]
    fn ring_buffer_evicts_oldest_and_redacts_pii() {
        let buf = LogRingBuffer::new(3);
        buf.log(LogLevel::Info, "sim", "first msg");
        buf.log(LogLevel::Warn, "net", "Bearer super_secret_token");
        buf.log(LogLevel::Error, "auth", "user alice@example.com failed");
        buf.log(LogLevel::Fatal, "gpu", "device lost");

        let snap = buf.snapshot();
        assert_eq!(snap.len(), 3);
        assert_eq!(snap[0].message, "Bearer [REDACTED]");
        assert_eq!(snap[1].message, "user [REDACTED] failed");
        assert_eq!(snap[2].message, "device lost");
        assert_eq!(snap[2].level, LogLevel::Fatal);
    }

    #[test]
    fn read_log_file_tail_reads_suffix_and_redacts() {
        let path = temp_file_path("app.log");
        {
            let mut f = File::create(&path).unwrap();
            writeln!(f, "AAAA_OLD_LINE_THAT_SHOULD_BE_DROPPED").unwrap();
            write!(f, "tail token=secret123 user=bob@example.com").unwrap();
        }

        let tail = read_log_file_tail(&path, 41).unwrap();
        let _ = fs::remove_file(&path);
        assert_eq!(tail, "tail token=[REDACTED] user=[REDACTED]");
    }

    #[test]
    fn read_log_file_tail_rejects_parent_traversal() {
        let err = read_log_file_tail(Path::new("../Cargo.toml"), 1024).unwrap_err();
        assert!(matches!(err, LogFileError::UnsafePath(_)));
    }

    #[test]
    fn read_minidump_validates_mdmp_magic() {
        let valid_path = temp_file_path("valid.dmp");
        fs::write(&valid_path, b"MDMP\x93\xa7\x00\x00payload").unwrap();
        let data = read_minidump_attachment(&valid_path, 1024).unwrap();
        let _ = fs::remove_file(&valid_path);
        assert_eq!(&data[..4], &MINIDUMP_MAGIC);

        let bad_path = temp_file_path("bad.dmp");
        fs::write(&bad_path, b"MZ\x90\x00not_a_minidump").unwrap();
        let err = read_minidump_attachment(&bad_path, 1024).unwrap_err();
        let _ = fs::remove_file(&bad_path);
        assert!(matches!(err, LogFileError::InvalidMinidumpMagic));
    }

    #[test]
    fn utc_timestamp_formats_known_epoch_correctly() {
        assert_eq!(format_utc_timestamp(UNIX_EPOCH), "1970-01-01T00:00:00.000Z");
        // 2026-12-23T21:18:17.250Z = 1798060697.250s
        let ts = UNIX_EPOCH + Duration::from_secs(1_798_060_697) + Duration::from_millis(250);
        assert_eq!(format_utc_timestamp(ts), "2026-12-23T21:18:17.250Z");
    }
}
