use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::panic::PanicHookInfo;
use std::rc::{Rc, Weak};
use std::sync::Once;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use wasm_bindgen::prelude::*;

const WASM_PAGE_BYTES: usize = 65_536;
const DEFAULT_MAX_ENTRIES: usize = 256;
const MAX_STATE_ENTRIES: usize = 128;

static PANIC_HOOK_INIT: Once = Once::new();

thread_local! {
    static HOOK_TARGETS: RefCell<Vec<Weak<RefCell<CollectorState>>>> = const { RefCell::new(Vec::new()) };
}

/// Returns the crate version string for smoke-checking the WASM bridge.
#[wasm_bindgen]
pub fn bug_smasher_wasm_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Returns current linear memory pages for memory 0 on wasm32 targets (0 on native targets).
#[must_use]
pub fn current_memory_pages() -> usize {
    #[cfg(target_arch = "wasm32")]
    {
        core::arch::wasm32::memory_size(0)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        0
    }
}

/// Returns current linear memory bytes for memory 0 on wasm32 targets (0 on native targets).
#[must_use]
pub fn current_memory_bytes() -> usize {
    current_memory_pages().saturating_mul(WASM_PAGE_BYTES)
}

/// Structured WASM log entry compatible with `@bug-smasher/shared` `AppLogEntry`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WasmLogEntry {
    pub timestamp: String,
    pub level: String,
    pub source: String,
    pub message: String,
}

/// Captured panic details stored in the bounded ring buffer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WasmPanicRecord {
    pub timestamp: String,
    pub message: String,
    pub location: String,
}

/// Per-module diagnostics block compatible with `@bug-smasher/shared` `WasmModuleInfo`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WasmModuleDiagnostics {
    pub name: String,
    pub version: String,
    pub memory_bytes: usize,
    pub memory_pages: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_panic_message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_panic_location: Option<String>,
}

/// Diagnostics payload compatible with `@bug-smasher/shared` `WasmDiagnosticsSummary` + `AppLogEntry[]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WasmDiagnosticsPayload {
    pub modules: Vec<WasmModuleDiagnostics>,
    pub total_memory_bytes: usize,
    pub panic_count: usize,
    pub captured_at: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub custom_state: BTreeMap<String, Value>,
    pub logs: Vec<WasmLogEntry>,
}

/// Pure-Rust bounded state backing `BugSmasherWasmCollector`.
#[derive(Debug)]
pub struct CollectorState {
    module_name: String,
    max_entries: usize,
    sequence: u64,
    total_panics: usize,
    logs: VecDeque<WasmLogEntry>,
    panics: VecDeque<WasmPanicRecord>,
    custom_state: BTreeMap<String, Value>,
}

impl CollectorState {
    /// Creates a new bounded collector state for the given WASM module name.
    pub fn new(module_name: String, max_entries: usize) -> Self {
        let trimmed = module_name.trim();
        let normalized_name = if trimmed.is_empty() {
            "wasm-module".to_string()
        } else if trimmed.len() == module_name.len() && trimmed.chars().count() <= 128 {
            module_name
        } else {
            trimmed.chars().take(128).collect()
        };
        let bounded_max = if max_entries == 0 {
            DEFAULT_MAX_ENTRIES
        } else {
            max_entries
        };

        Self {
            module_name: normalized_name,
            max_entries: bounded_max,
            sequence: 0,
            total_panics: 0,
            logs: VecDeque::with_capacity(bounded_max.min(DEFAULT_MAX_ENTRIES)),
            panics: VecDeque::with_capacity(bounded_max.min(64)),
            custom_state: BTreeMap::new(),
        }
    }

    fn next_timestamp(&mut self) -> String {
        self.sequence = self.sequence.saturating_add(1);
        let millis = self.sequence % 1000;
        let total_secs = self.sequence / 1000;
        let secs = total_secs % 60;
        let mins = (total_secs / 60) % 60;
        let hours = (total_secs / 3600) % 24;
        format!("1970-01-01T{hours:02}:{mins:02}:{secs:02}.{millis:03}Z")
    }

    fn normalize_level(level: &str) -> String {
        match level.trim().to_ascii_lowercase().as_str() {
            "trace" => "trace".to_string(),
            "debug" => "debug".to_string(),
            "warn" | "warning" => "warn".to_string(),
            "error" => "error".to_string(),
            "fatal" => "fatal".to_string(),
            _ => "info".to_string(),
        }
    }

    /// Pushes a structured log entry, evicting the oldest entry if at capacity.
    pub fn record_log(&mut self, level: &str, message: &str) {
        if self.logs.len() >= self.max_entries {
            self.logs.pop_front();
        }
        let timestamp = self.next_timestamp();
        let entry = WasmLogEntry {
            timestamp,
            level: Self::normalize_level(level),
            source: format!("wasm:{}", self.module_name),
            message: message.chars().take(4096).collect(),
        };
        self.logs.push_back(entry);
    }

    /// Records a panic message and location into both the panic ring buffer and the error log stream.
    pub fn record_panic(&mut self, message: &str, location: &str) {
        self.total_panics = self.total_panics.saturating_add(1);
        if self.panics.len() >= self.max_entries {
            self.panics.pop_front();
        }
        let timestamp = self.next_timestamp();
        let clean_message: String = message.chars().take(4096).collect();
        let clean_location: String = location.chars().take(512).collect();

        self.panics.push_back(WasmPanicRecord {
            timestamp: timestamp.clone(),
            message: clean_message.clone(),
            location: clean_location.clone(),
        });

        let log_msg = if clean_location.is_empty() {
            format!("WASM panic: {clean_message}")
        } else {
            format!("WASM panic at {clean_location}: {clean_message}")
        };
        if self.logs.len() >= self.max_entries {
            self.logs.pop_front();
        }
        self.logs.push_back(WasmLogEntry {
            timestamp,
            level: "fatal".to_string(),
            source: format!("wasm:{}", self.module_name),
            message: log_msg,
        });
    }

    /// Inserts or updates a custom diagnostic state key using a JSON-encoded value.
    pub fn set_state_entry(&mut self, key: &str, value_json: &str) {
        let clean_key: String = key.trim().chars().take(128).collect();
        if clean_key.is_empty() {
            return;
        }
        if !self.custom_state.contains_key(&clean_key)
            && self.custom_state.len() >= MAX_STATE_ENTRIES
        {
            return;
        }
        let normalized_value = match serde_json::from_str::<Value>(value_json) {
            Ok(val @ (Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_))) => val,
            Ok(other) => Value::String(other.to_string()),
            Err(_) => Value::String(value_json.chars().take(1024).collect()),
        };
        self.custom_state.insert(clean_key, normalized_value);
    }

    /// Builds a diagnostics payload and drains buffered logs and panics.
    pub fn drain_diagnostics(&mut self) -> WasmDiagnosticsPayload {
        let captured_at = self.next_timestamp();
        let memory_pages = current_memory_pages();
        let memory_bytes = current_memory_bytes();
        let last_panic = self.panics.back().cloned();

        let module_info = WasmModuleDiagnostics {
            name: self.module_name.clone(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            memory_bytes,
            memory_pages,
            last_panic_message: last_panic.as_ref().map(|p| p.message.clone()),
            last_panic_location: last_panic.and_then(|p| {
                if p.location.is_empty() {
                    None
                } else {
                    Some(p.location)
                }
            }),
        };

        let payload = WasmDiagnosticsPayload {
            modules: vec![module_info],
            total_memory_bytes: memory_bytes,
            panic_count: self.total_panics,
            captured_at,
            custom_state: self.custom_state.clone(),
            logs: self.logs.drain(..).collect(),
        };

        self.panics.clear();
        self.total_panics = 0;

        payload
    }

    /// Returns the number of recorded panics since the last drain or clear.
    pub fn panic_count(&self) -> usize {
        self.total_panics
    }

    /// Returns the number of buffered log entries.
    pub fn log_count(&self) -> usize {
        self.logs.len()
    }

    /// Clears all buffered logs, panics, and custom state entries.
    pub fn clear(&mut self) {
        self.logs.clear();
        self.panics.clear();
        self.custom_state.clear();
        self.total_panics = 0;
    }
}

fn format_panic_payload(info: &PanicHookInfo<'_>) -> String {
    if let Some(s) = info.payload().downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = info.payload().downcast_ref::<String>() {
        s.clone()
    } else {
        "WASM panic occurred".to_string()
    }
}

fn format_panic_location(info: &PanicHookInfo<'_>) -> String {
    info.location().map_or_else(String::new, |loc| {
        format!("{}:{}:{}", loc.file(), loc.line(), loc.column())
    })
}

fn dispatch_panic_to_thread_collectors(info: &PanicHookInfo<'_>) {
    let message = format_panic_payload(info);
    let location = format_panic_location(info);

    let _ = HOOK_TARGETS.try_with(|targets_cell| {
        if let Ok(mut targets) = targets_cell.try_borrow_mut() {
            targets.retain(|weak| {
                if let Some(rc_state) = weak.upgrade() {
                    if let Ok(mut state) = rc_state.try_borrow_mut() {
                        state.record_panic(&message, &location);
                    }
                    true
                } else {
                    false
                }
            });
        }
    });
}

/// WebAssembly-exported collector bridging Rust/WASM panic & telemetry streams to `@bug-smasher/web-sdk`.
#[wasm_bindgen]
#[derive(Debug)]
pub struct BugSmasherWasmCollector {
    state: Rc<RefCell<CollectorState>>,
}

#[wasm_bindgen]
impl BugSmasherWasmCollector {
    /// Creates a new collector with a bounded ring buffer capacity.
    #[wasm_bindgen(constructor)]
    pub fn new(module_name: String, max_entries: usize) -> Self {
        Self {
            state: Rc::new(RefCell::new(CollectorState::new(module_name, max_entries))),
        }
    }

    /// Installs a safe global panic hook that captures panic messages and source locations into this collector.
    pub fn install_panic_hook(&self) {
        let weak_handle = Rc::downgrade(&self.state);
        HOOK_TARGETS.with(|targets_cell| {
            let mut targets = targets_cell.borrow_mut();
            targets.retain(|existing| existing.strong_count() > 0);
            if !targets.iter().any(|existing| existing.ptr_eq(&weak_handle)) {
                targets.push(weak_handle);
            }
        });

        PANIC_HOOK_INIT.call_once(|| {
            let previous_hook = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                dispatch_panic_to_thread_collectors(info);
                previous_hook(info);
            }));
        });
    }

    /// Records a structured log entry into the bounded ring buffer.
    pub fn record_log(&self, level: &str, message: &str) {
        self.state.borrow_mut().record_log(level, message);
    }

    /// Manually records a panic message and source location into the collector.
    pub fn record_panic(&self, message: &str, location: &str) {
        self.state.borrow_mut().record_panic(message, location);
    }

    /// Stores a JSON-encoded custom state entry for inclusion in `WasmDiagnosticsSummary.customState`.
    pub fn set_state_entry(&self, key: &str, value_json: &str) {
        self.state.borrow_mut().set_state_entry(key, value_json);
    }

    /// Emits a JSON string compatible with `WasmDiagnosticsSummary` and `AppLogEntry[]`, draining buffered logs/panics.
    pub fn drain_diagnostics_json(&self) -> String {
        let payload = self.state.borrow_mut().drain_diagnostics();
        serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string())
    }

    /// Returns the number of captured panics awaiting drain.
    pub fn panic_count(&self) -> usize {
        self.state.borrow().panic_count()
    }

    /// Returns the number of buffered log entries awaiting drain.
    pub fn log_count(&self) -> usize {
        self.state.borrow().log_count()
    }

    /// Clears all buffered logs, panics, and custom state entries.
    pub fn clear(&self) {
        self.state.borrow_mut().clear();
    }

    /// Returns linear memory pages (64 KiB each) on wasm32 targets, or 0 on native targets.
    pub fn memory_pages() -> usize {
        current_memory_pages()
    }

    /// Returns linear memory size in bytes on wasm32 targets, or 0 on native targets.
    pub fn memory_bytes() -> usize {
        current_memory_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_non_empty() {
        assert_ne!(bug_smasher_wasm_version(), "");
    }

    #[test]
    fn collector_state_enforces_ring_buffer_bounds() {
        let mut state = CollectorState::new("gravitation".to_string(), 3);
        state.record_log("info", "msg-1");
        state.record_log("warn", "msg-2");
        state.record_log("error", "msg-3");
        state.record_log("debug", "msg-4");

        assert_eq!(state.log_count(), 3);
        let payload = state.drain_diagnostics();
        assert_eq!(payload.logs.len(), 3);
        assert_eq!(payload.logs[0].message, "msg-2");
        assert_eq!(payload.logs[1].message, "msg-3");
        assert_eq!(payload.logs[2].message, "msg-4");
        assert_eq!(payload.logs[0].level, "warn");
        assert_eq!(payload.logs[2].level, "debug");
        assert_eq!(state.log_count(), 0);
    }

    #[test]
    fn collector_records_panics_and_custom_state_and_drains_json() {
        let collector = BugSmasherWasmCollector::new("gravitation-sim".to_string(), 16);
        collector.record_log("info", "step 100");
        collector.record_panic("index out of bounds", "src/physics.rs:42:13");
        collector.set_state_entry("bodyCount", "4096");
        collector.set_state_entry("paused", "false");
        collector.set_state_entry("meta", r#"{"solver":"barnes-hut"}"#);

        assert_eq!(collector.panic_count(), 1);
        assert_eq!(collector.log_count(), 2);

        let json = collector.drain_diagnostics_json();
        let parsed: WasmDiagnosticsPayload =
            serde_json::from_str(&json).expect("drained JSON should deserialize cleanly");

        assert_eq!(parsed.modules.len(), 1);
        assert_eq!(parsed.modules[0].name, "gravitation-sim");
        assert_eq!(
            parsed.modules[0].last_panic_message.as_deref(),
            Some("index out of bounds")
        );
        assert_eq!(
            parsed.modules[0].last_panic_location.as_deref(),
            Some("src/physics.rs:42:13")
        );
        assert_eq!(parsed.panic_count, 1);
        assert_eq!(parsed.logs.len(), 2);
        assert_eq!(parsed.logs[1].level, "fatal");
        assert_eq!(
            parsed.custom_state.get("bodyCount"),
            Some(&Value::from(4096))
        );
        assert_eq!(parsed.custom_state.get("paused"), Some(&Value::from(false)));
        assert_eq!(
            parsed.custom_state.get("meta"),
            Some(&Value::from(r#"{"solver":"barnes-hut"}"#))
        );

        assert_eq!(collector.panic_count(), 0);
        assert_eq!(collector.log_count(), 0);

        collector.clear();
        assert_eq!(collector.log_count(), 0);
        assert_eq!(BugSmasherWasmCollector::memory_pages(), 0);
        assert_eq!(BugSmasherWasmCollector::memory_bytes(), 0);
    }

    #[test]
    fn panic_hook_captures_caught_panic_safely() {
        let collector = BugSmasherWasmCollector::new("panic-test".to_string(), 8);
        collector.install_panic_hook();

        let caught = std::panic::catch_unwind(|| {
            panic!("synthetic panic for collector verification");
        });
        assert!(caught.is_err());
        assert_eq!(collector.panic_count(), 1);

        let json = collector.drain_diagnostics_json();
        let parsed: WasmDiagnosticsPayload =
            serde_json::from_str(&json).expect("drained JSON should deserialize");
        assert_eq!(parsed.panic_count, 1);
        assert_eq!(
            parsed.modules[0].last_panic_message.as_deref(),
            Some("synthetic panic for collector verification")
        );
        assert!(
            parsed.modules[0]
                .last_panic_location
                .as_deref()
                .is_some_and(|loc| loc.contains("lib.rs"))
        );
    }
}
