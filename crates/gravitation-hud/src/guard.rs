//! `< 30 FPS` adaptive performance guard and native JSON settings persistence.

use std::path::{Path, PathBuf};

use gravitation_render_wgpu::{step_down_quality, NativeQualityTier, RenderQualitySettings};
use serde::{Deserialize, Serialize};

const MIN_FPS_THRESHOLD: f32 = 30.0;
const MAX_FRAME_MS_THRESHOLD: f32 = 1000.0 / MIN_FPS_THRESHOLD; // 33.33 ms
const WARMUP_SEC: f32 = 2.0;
const SUSTAINED_LOW_SEC: f32 = 3.0;
const COOLDOWN_SEC: f32 = 4.0;

fn default_true() -> bool {
    true
}

/// User & auto-tuned native settings persisted as JSON to OS app-data storage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct PersistedNativeSettings {
    pub tier_code: u8,
    pub msaa_samples: u32,
    pub enable_hdr_bloom: bool,
    pub enable_gravitational_lensing: bool,
    pub max_particles: usize,
    #[serde(default)]
    pub render_scale: Option<f32>,
    pub show_spacetime_grid: bool,
    pub show_orbit_trails: bool,
    #[serde(default = "default_true")]
    pub show_habitable_zone: bool,
    #[serde(default = "default_true")]
    pub show_floating_labels: bool,
    pub invert_controls: bool,
    pub audio_muted: bool,
    pub auto_downgraded: bool,
    #[serde(default)]
    pub completed_challenges: Vec<String>,
}

impl Default for PersistedNativeSettings {
    fn default() -> Self {
        let quality = RenderQualitySettings::for_tier(NativeQualityTier::High);
        Self::from_state(&quality, false, true, false)
    }
}

impl PersistedNativeSettings {
    pub fn from_state(
        quality: &RenderQualitySettings,
        invert_controls: bool,
        audio_muted: bool,
        auto_downgraded: bool,
    ) -> Self {
        Self {
            tier_code: quality.tier as u8,
            msaa_samples: quality.msaa_samples,
            enable_hdr_bloom: quality.enable_hdr_bloom,
            enable_gravitational_lensing: quality.enable_gravitational_lensing,
            max_particles: quality.max_particles,
            render_scale: Some(quality.render_scale),
            show_spacetime_grid: quality.show_spacetime_grid,
            show_orbit_trails: quality.show_orbit_trails,
            show_habitable_zone: quality.show_habitable_zone,
            show_floating_labels: quality.show_floating_labels,
            invert_controls,
            audio_muted,
            auto_downgraded,
            completed_challenges: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_completed_challenges(mut self, keys: Vec<String>) -> Self {
        self.completed_challenges = keys;
        self
    }

    pub fn apply_to_quality(&self, quality: &mut RenderQualitySettings) {
        let tier = match self.tier_code {
            1 => NativeQualityTier::Balanced,
            3 => NativeQualityTier::Ultra,
            _ => NativeQualityTier::High,
        };
        quality.tier = tier;
        quality.msaa_samples = if self.msaa_samples == 4 { 4 } else { 1 };
        quality.enable_hdr_bloom = self.enable_hdr_bloom;
        quality.enable_gravitational_lensing = self.enable_gravitational_lensing;
        quality.max_particles = self.max_particles.clamp(2_000, 250_000);
        if let Some(scale) = self.render_scale {
            if scale.is_finite() {
                quality.render_scale = scale.clamp(0.5, 1.0);
            }
        } else {
            quality.render_scale = RenderQualitySettings::for_tier(tier).render_scale;
        }
        quality.show_spacetime_grid = self.show_spacetime_grid;
        quality.show_orbit_trails = self.show_orbit_trails;
        quality.show_habitable_zone = self.show_habitable_zone;
        quality.show_floating_labels = self.show_floating_labels;
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| format!("failed to create settings directory: {err}"))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|err| format!("failed to serialize settings: {err}"))?;
        std::fs::write(path, json).map_err(|err| format!("failed to write settings file: {err}"))
    }

    pub fn load_from_path(path: &Path) -> Option<Self> {
        let raw = std::fs::read_to_string(path).ok()?;
        serde_json::from_str::<Self>(&raw).ok()
    }

    /// Standard OS config path: `%APPDATA%\Gravitation\settings.json` on Windows,
    /// `$XDG_CONFIG_HOME/gravitation/settings.json` or `$HOME/.config/gravitation/settings.json` on Unix.
    pub fn default_desktop_settings_path() -> Option<PathBuf> {
        if cfg!(target_os = "windows") {
            std::env::var_os("APPDATA")
                .map(|dir| PathBuf::from(dir).join("Gravitation").join("settings.json"))
        } else if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            Some(PathBuf::from(xdg).join("gravitation").join("settings.json"))
        } else {
            std::env::var_os("HOME").map(|home| {
                PathBuf::from(home)
                    .join(".config")
                    .join("gravitation")
                    .join("settings.json")
            })
        }
    }
}

/// Rolling frame-time governor that progressively steps down quality if FPS stays `< 30`.
#[derive(Debug)]
pub struct AdaptivePerformanceGuard {
    ema_frame_ms: f32,
    warmup_elapsed_sec: f32,
    low_fps_elapsed_sec: f32,
    cooldown_remaining_sec: f32,
    auto_downgraded: bool,
    initialized: bool,
}

impl Default for AdaptivePerformanceGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl AdaptivePerformanceGuard {
    pub fn new() -> Self {
        Self {
            ema_frame_ms: 16.67,
            warmup_elapsed_sec: 0.0,
            low_fps_elapsed_sec: 0.0,
            cooldown_remaining_sec: 0.0,
            auto_downgraded: false,
            initialized: false,
        }
    }

    pub fn fps(&self) -> f32 {
        if self.ema_frame_ms <= 0.1 {
            60.0
        } else {
            (1000.0 / self.ema_frame_ms).min(240.0)
        }
    }

    pub fn avg_frame_ms(&self) -> f32 {
        self.ema_frame_ms
    }

    pub fn is_auto_downgraded(&self) -> bool {
        self.auto_downgraded
    }

    pub fn set_auto_downgraded(&mut self, value: bool) {
        self.auto_downgraded = value;
    }

    pub fn notify_scene_reset(&mut self) {
        self.warmup_elapsed_sec = 0.0;
        self.low_fps_elapsed_sec = 0.0;
        self.cooldown_remaining_sec = 0.0;
    }

    /// Record a frame duration in seconds and optionally step down `quality` to hold `>= 30 FPS`.
    /// Returns a human-readable notification message if a downgrade occurred.
    pub fn record_frame(
        &mut self,
        dt_sec: f32,
        quality: &mut RenderQualitySettings,
    ) -> Option<String> {
        if !dt_sec.is_finite() || dt_sec <= 0.0 {
            return None;
        }
        // Ignore single-frame OS hitch spikes above 1s.
        let clamped_dt = dt_sec.min(1.0);
        let frame_ms = clamped_dt * 1000.0;

        if self.initialized {
            self.ema_frame_ms = self.ema_frame_ms * 0.88 + frame_ms * 0.12;
        } else {
            self.ema_frame_ms = frame_ms;
            self.initialized = true;
        }

        if self.warmup_elapsed_sec < WARMUP_SEC {
            self.warmup_elapsed_sec += clamped_dt;
            return None;
        }
        if self.cooldown_remaining_sec > 0.0 {
            self.cooldown_remaining_sec = (self.cooldown_remaining_sec - clamped_dt).max(0.0);
            return None;
        }

        if self.ema_frame_ms > MAX_FRAME_MS_THRESHOLD {
            self.low_fps_elapsed_sec += clamped_dt;
            if self.low_fps_elapsed_sec >= SUSTAINED_LOW_SEC {
                self.low_fps_elapsed_sec = 0.0;
                self.cooldown_remaining_sec = COOLDOWN_SEC;
                if step_down_quality(quality) {
                    self.auto_downgraded = true;
                    // Reset rolling EMA so a one-frame pipeline/target rebuild hitch never cascades.
                    self.initialized = false;
                    self.ema_frame_ms = 16.67;
                    return Some(format!(
                        "Auto-tuned quality to keep ≥ 30 FPS ({}, scale {:.0}%, {}× MSAA, {} bloom mips, {} particles)",
                        quality.tier.label(),
                        quality.render_scale * 100.0,
                        quality.msaa_samples,
                        quality.bloom_mips,
                        quality.max_particles,
                    ));
                }
            }
        } else {
            self.low_fps_elapsed_sec = (self.low_fps_elapsed_sec - clamped_dt * 0.5).max(0.0);
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_scale_defaults_to_tier_for_legacy_json_and_round_trips() {
        let legacy_json = r#"{
            "tier_code": 2,
            "msaa_samples": 1,
            "enable_hdr_bloom": true,
            "enable_gravitational_lensing": true,
            "max_particles": 25000,
            "show_spacetime_grid": false,
            "show_orbit_trails": true,
            "invert_controls": false,
            "audio_muted": true,
            "auto_downgraded": false
        }"#;
        let legacy: PersistedNativeSettings =
            serde_json::from_str(legacy_json).expect("legacy settings json must parse");
        assert!(legacy.render_scale.is_none());
        let mut legacy_applied = RenderQualitySettings::for_tier(NativeQualityTier::Ultra);
        legacy.apply_to_quality(&mut legacy_applied);
        assert!((legacy_applied.render_scale - 0.90).abs() < 1e-6);

        let mut quality = RenderQualitySettings::for_tier(NativeQualityTier::High);
        quality.render_scale = 0.75;
        let saved = PersistedNativeSettings::from_state(&quality, false, true, false);
        let raw = serde_json::to_string(&saved).expect("serialize");
        let parsed: PersistedNativeSettings = serde_json::from_str(&raw).expect("deserialize");
        assert_eq!(parsed.render_scale, Some(0.75));

        let mut applied = RenderQualitySettings::for_tier(NativeQualityTier::Ultra);
        parsed.apply_to_quality(&mut applied);
        assert!((applied.render_scale - 0.75).abs() < 1e-6);

        let mut clamped_low = parsed.clone();
        clamped_low.render_scale = Some(0.1);
        clamped_low.apply_to_quality(&mut applied);
        assert!((applied.render_scale - 0.5).abs() < 1e-6);
    }
}
