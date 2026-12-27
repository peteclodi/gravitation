//! Safe WebAssembly SIMD bridge for `gravitation-sim`.
//!
//! Exposes pre-allocated flat linear-memory buffers (`f32`/`f64`/`u32`) for zero-copy
//! GPU uploads and zero GC pauses inside the browser render loop.

use bug_smasher_wasm::BugSmasherWasmCollector;
use gravitation_core::{RelativityMode, Vec3};
use gravitation_sim::{
    decode_body_kind, decode_relativity_mode, decode_scenario_kind, encode_orbit_classification,
    SimRuntime,
};
use wasm_bindgen::prelude::*;

const BUG_SMASHER_MODULE_NAME: &str = "gravitation-wasm";
const BUG_SMASHER_LOG_CAPACITY: usize = 256;

fn relativity_mode_label(mode: RelativityMode) -> &'static str {
    match mode {
        RelativityMode::NewtonianOnly => "NewtonianOnly",
        RelativityMode::PostNewtonian1PN => "PostNewtonian1PN",
        RelativityMode::PostNewtonianFull => "PostNewtonianFull",
    }
}

pub use gravitation_sim::{
    AUTO_ORBIT_LEN, BODY_STRIDE, DIAGNOSTICS_LEN, EVENT_STRIDE, PARTICLE_STRIDE,
    PREVIEW_ELEMENTS_LEN,
};

/// WebAssembly simulation wrapper with zero-copy flat output buffers delegating to `SimRuntime`.
#[wasm_bindgen]
#[derive(Debug)]
pub struct WasmSimulation {
    inner: SimRuntime,
    bug_smasher: BugSmasherWasmCollector,
}

#[wasm_bindgen]
impl WasmSimulation {
    #[wasm_bindgen(constructor)]
    pub fn new(scenario_code: u8) -> Self {
        Self {
            inner: SimRuntime::new(decode_scenario_kind(scenario_code)),
            bug_smasher: BugSmasherWasmCollector::new(
                BUG_SMASHER_MODULE_NAME.to_string(),
                BUG_SMASHER_LOG_CAPACITY,
            ),
        }
    }

    /// Installs the idempotent Bug Smasher WASM panic hook for this simulation instance.
    pub fn install_bug_smasher_panic_hook(&self) {
        self.bug_smasher.install_panic_hook();
    }

    /// Records a structured log message in the bounded Bug Smasher WASM diagnostic ring buffer.
    pub fn record_bug_smasher_log(&self, level: &str, message: &str) {
        self.bug_smasher.record_log(level, message);
    }

    /// Snapshots live simulation & linear-memory telemetry and drains buffered WASM logs/panics as JSON.
    pub fn drain_bug_smasher_diagnostics_json(&self) -> String {
        let config = self.inner.sim().config();
        self.bug_smasher
            .set_state_entry("body_count", &self.inner.body_count().to_string());
        self.bug_smasher
            .set_state_entry("particle_count", &self.inner.particle_count().to_string());
        self.bug_smasher
            .set_state_entry("sim_time_days", &self.inner.time_days().to_string());
        self.bug_smasher.set_state_entry(
            "relativity_mode",
            &format!("\"{}\"", relativity_mode_label(config.relativity_mode)),
        );
        self.bug_smasher.set_state_entry(
            "collisions_enabled",
            if config.enable_collisions {
                "true"
            } else {
                "false"
            },
        );
        self.bug_smasher.set_state_entry(
            "memory_pages",
            &BugSmasherWasmCollector::memory_pages().to_string(),
        );
        self.bug_smasher.set_state_entry(
            "memory_bytes",
            &BugSmasherWasmCollector::memory_bytes().to_string(),
        );
        self.bug_smasher.drain_diagnostics_json()
    }

    pub fn load_scenario(&mut self, scenario_code: u8) {
        self.inner
            .load_scenario(decode_scenario_kind(scenario_code));
    }

    pub fn load_solar_system_at_jd(&mut self, jd_utc: f64) {
        self.inner.load_solar_system_at_julian_date(jd_utc);
    }

    pub fn set_max_particles(&mut self, max_particles: usize) {
        self.inner.set_max_particles(max_particles);
    }

    pub fn step(&mut self, dt_days: f64) {
        self.inner.step_bounded(dt_days, 64);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_preset_body(
        &mut self,
        kind_code: u8,
        x: f64,
        y: f64,
        z: f64,
        vx: f64,
        vy: f64,
        vz: f64,
    ) -> u32 {
        let id = self.inner.add_preset_body(
            decode_body_kind(kind_code),
            Vec3::new(x, y, z),
            Vec3::new(vx, vy, vz),
        );
        u32::try_from(id).unwrap_or(u32::MAX)
    }

    pub fn add_body_auto_orbit(
        &mut self,
        kind_code: u8,
        x: f64,
        y: f64,
        z: f64,
        retrograde: bool,
        balance_recoil: bool,
    ) -> u32 {
        let id = self.inner.add_body_auto_orbit(
            decode_body_kind(kind_code),
            Vec3::new(x, y, z),
            retrograde,
            balance_recoil,
        );
        u32::try_from(id).unwrap_or(u32::MAX)
    }

    pub fn remove_body(&mut self, id: u32) -> bool {
        self.inner.remove_body(u64::from(id))
    }

    pub fn reposition_body(
        &mut self,
        id: u32,
        x: f64,
        y: f64,
        z: f64,
        auto_reorbit: bool,
        retrograde: bool,
    ) -> bool {
        self.inner
            .reposition_body(u64::from(id), Vec3::new(x, y, z), auto_reorbit, retrograde)
    }

    pub fn set_relativity_mode(&mut self, mode_code: u8) {
        self.inner
            .set_relativity_mode(decode_relativity_mode(mode_code));
    }

    pub fn set_speed_of_light_scale(&mut self, scale: f64) {
        self.inner.set_speed_of_light_scale(scale);
    }

    pub fn set_collisions_enabled(&mut self, enabled: bool) {
        self.inner.set_collisions_enabled(enabled);
    }

    pub fn set_roche_enabled(&mut self, enabled: bool) {
        self.inner.set_roche_enabled(enabled);
    }

    pub fn zero_barycenter_momentum(&mut self) {
        self.inner.zero_barycenter_momentum();
    }

    pub fn body_count(&self) -> usize {
        self.inner.body_count()
    }

    pub fn particle_count(&self) -> usize {
        self.inner.particle_count()
    }

    pub fn time_days(&self) -> f64 {
        self.inner.time_days()
    }

    /// Pack floating-origin body states, IDs, particles, and system diagnostics into
    /// pre-allocated WASM buffers for zero-copy JavaScript/WebGPU reads.
    pub fn sync_render_buffers(&mut self, origin_x: f64, origin_y: f64, origin_z: f64) {
        self.inner
            .sync_render_buffers(Vec3::new(origin_x, origin_y, origin_z));
    }

    /// Evaluate a smooth `(segments + 1)^2` spacetime curvature well heightfield
    /// including causal retarded-time quadrupole gravitational-wave ripples and merger ringdown.
    pub fn update_spacetime_grid(
        &mut self,
        center_x: f64,
        center_y: f64,
        center_z: f64,
        half_extent_au: f64,
        segments: usize,
        gw_ripple_amp: f64,
    ) {
        self.inner.update_spacetime_grid(
            Vec3::new(center_x, center_y, center_z),
            half_extent_au,
            segments,
            gw_ripple_amp,
        );
    }

    pub fn compute_auto_orbit_into_scratch(
        &mut self,
        kind_code: u8,
        x: f64,
        y: f64,
        z: f64,
        retrograde: bool,
    ) -> bool {
        self.inner.compute_auto_orbit_into_scratch(
            decode_body_kind(kind_code),
            Vec3::new(x, y, z),
            retrograde,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn predict_placement(
        &mut self,
        kind_code: u8,
        x: f64,
        y: f64,
        z: f64,
        vx: f64,
        vy: f64,
        vz: f64,
        num_samples: usize,
        snapped: bool,
    ) -> u8 {
        let class = self.inner.predict_placement(
            decode_body_kind(kind_code),
            Vec3::new(x, y, z),
            Vec3::new(vx, vy, vz),
            num_samples,
            snapped,
        );
        encode_orbit_classification(class)
    }

    pub fn clear_events(&mut self) {
        self.inner.clear_events();
    }

    // Zero-copy linear-memory buffer pointers and lengths.
    pub fn render_buffer_ptr(&self) -> usize {
        self.inner.render_f32().as_ptr() as usize
    }

    pub fn render_buffer_len(&self) -> usize {
        self.inner.render_f32().len()
    }

    pub fn body_ids_ptr(&self) -> usize {
        self.inner.body_ids_u32().as_ptr() as usize
    }

    pub fn body_ids_len(&self) -> usize {
        self.inner.body_ids_u32().len()
    }

    pub fn particles_buffer_ptr(&self) -> usize {
        self.inner.particles_f32().as_ptr() as usize
    }

    pub fn particles_buffer_len(&self) -> usize {
        self.inner.particles_f32().len()
    }

    pub fn spacetime_grid_ptr(&self) -> usize {
        self.inner.spacetime_grid_f32().as_ptr() as usize
    }

    pub fn spacetime_grid_len(&self) -> usize {
        self.inner.spacetime_grid_f32().len()
    }

    pub fn spacetime_ripple_ptr(&self) -> usize {
        self.inner.spacetime_ripple_f32().as_ptr() as usize
    }

    pub fn spacetime_ripple_len(&self) -> usize {
        self.inner.spacetime_ripple_f32().len()
    }

    pub fn diagnostics_ptr(&self) -> usize {
        self.inner.diagnostics_f64().as_ptr() as usize
    }

    pub fn events_ptr(&self) -> usize {
        self.inner.events_f64().as_ptr() as usize
    }

    pub fn events_len(&self) -> usize {
        self.inner.events_f64().len()
    }

    pub fn auto_orbit_ptr(&self) -> usize {
        self.inner.auto_orbit_f64().as_ptr() as usize
    }

    pub fn preview_comoving_ptr(&self) -> usize {
        self.inner.preview_comoving_f32().as_ptr() as usize
    }

    pub fn preview_comoving_len(&self) -> usize {
        self.inner.preview_comoving_f32().len()
    }

    pub fn preview_world_ptr(&self) -> usize {
        self.inner.preview_world_f32().as_ptr() as usize
    }

    pub fn preview_world_len(&self) -> usize {
        self.inner.preview_world_f32().len()
    }

    pub fn preview_elements_ptr(&self) -> usize {
        self.inner.preview_elements_f64().as_ptr() as usize
    }

    pub fn write_body_position_f64(&mut self, id: u32) -> bool {
        self.inner.write_body_position_f64(u64::from(id))
    }

    pub fn body_pos_f64_ptr(&self) -> usize {
        self.inner.body_pos_scratch_f64().as_ptr() as usize
    }
}

#[cfg(test)]
mod tests {
    use gravitation_core::units::{G, SATURN_RADIUS_AU, URANUS_RADIUS_AU};
    use gravitation_core::BodyKind;

    use super::*;

    #[test]
    fn wasm_abi_buffer_lengths_and_saturn_rings_parity() {
        let mut ws = WasmSimulation::new(1); // OurSolarSystem
        assert_eq!(ws.body_count(), 15);
        assert_eq!(ws.particle_count(), 2_820);
        assert_eq!(ws.render_buffer_len(), 15 * BODY_STRIDE);
        assert_eq!(ws.body_ids_len(), 15);
        assert_eq!(ws.particles_buffer_len(), 2_820 * PARTICLE_STRIDE);
        assert_ne!(ws.render_buffer_ptr(), 0);
        assert_ne!(ws.diagnostics_ptr(), 0);

        for _ in 0..60 {
            ws.step(6.0);
        }
        let saturn = ws
            .inner
            .bodies()
            .iter()
            .find(|b| b.kind == BodyKind::Saturn)
            .expect("Saturn present");
        let uranus = ws
            .inner
            .bodies()
            .iter()
            .find(|b| b.kind == BodyKind::Uranus)
            .expect("Uranus present");
        let pos = ws.inner.particles().positions();
        for i in 0..2_400 {
            let b3 = i * 3;
            let p = Vec3::new(pos[b3], pos[b3 + 1], pos[b3 + 2]);
            let dist = p.distance(saturn.position);
            assert!(
                (SATURN_RADIUS_AU * 1.22..=SATURN_RADIUS_AU * 2.38).contains(&dist),
                "Saturn ring particle escaped: {dist}"
            );
        }
        for i in 2_400..2_820 {
            let b3 = i * 3;
            let p = Vec3::new(pos[b3], pos[b3 + 1], pos[b3 + 2]);
            let dist = p.distance(uranus.position);
            assert!(
                (URANUS_RADIUS_AU * 1.60..=URANUS_RADIUS_AU * 2.04).contains(&dist),
                "Uranus ring particle escaped: {dist}"
            );
        }
    }

    #[test]
    fn wasm_ffi_codes_auto_orbit_and_reposition() {
        let mut ws = WasmSimulation::new(0); // BlankCosmos
        let sun_id = ws.add_preset_body(1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        assert_eq!(sun_id, 1);
        assert!(ws.compute_auto_orbit_into_scratch(5, 1.0, 0.0, 0.0, false));
        let vy = ws.inner.auto_orbit_f64()[2];
        assert_eq!(
            ws.predict_placement(5, 1.0, 0.0, 0.0, 0.0, vy, 0.0, 32, true),
            0
        );
        assert_eq!(ws.preview_comoving_len(), 32 * 3);
        assert_eq!(ws.preview_world_len(), 32 * 3);

        let earth_id = ws.add_body_auto_orbit(5, 1.0, 0.0, 0.0, false, false);
        assert!(ws.reposition_body(earth_id, 2.0, 0.0, 0.0, true, false));
        ws.sync_render_buffers(0.0, 0.0, 0.0);
        let speed_y = f64::from(ws.inner.render_f32()[BODY_STRIDE + 5]);
        let expected = (G / 2.0).sqrt();
        assert!((speed_y - expected).abs() / expected < 1e-3);
    }

    #[test]
    fn bug_smasher_diagnostics_json_captures_sim_state_and_logs() {
        let mut ws = WasmSimulation::new(1); // OurSolarSystem
        ws.set_relativity_mode(2); // PostNewtonianFull
        ws.set_collisions_enabled(false);
        ws.step(1.5);
        ws.record_bug_smasher_log("warn", "high eccentricity body detected");

        let json = ws.drain_bug_smasher_diagnostics_json();
        let parsed: serde_json::Value =
            serde_json::from_str(&json).expect("diagnostics JSON should parse cleanly");

        assert_eq!(parsed["modules"][0]["name"], "gravitation-wasm");
        assert_eq!(parsed["customState"]["body_count"], 15);
        assert_eq!(
            parsed["customState"]["relativity_mode"],
            "PostNewtonianFull"
        );
        assert_eq!(parsed["customState"]["collisions_enabled"], false);
        assert!(parsed["customState"]["sim_time_days"]
            .as_f64()
            .is_some_and(|t| t >= 1.5));
        assert!(parsed["customState"]["memory_pages"].is_number());
        assert!(parsed["customState"]["memory_bytes"].is_number());

        let logs = parsed["logs"].as_array().expect("logs array present");
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0]["level"], "warn");
        assert_eq!(logs[0]["source"], "wasm:gravitation-wasm");
        assert_eq!(logs[0]["message"], "high eccentricity body detected");

        // Second drain should have drained the log buffer while preserving current customState
        let second: serde_json::Value =
            serde_json::from_str(&ws.drain_bug_smasher_diagnostics_json()).expect("second drain");
        assert_eq!(second["logs"].as_array().map(Vec::len), Some(0));
    }

    #[test]
    fn bug_smasher_panic_hook_is_idempotent_and_captures_panics() {
        let ws = WasmSimulation::new(0);
        ws.install_bug_smasher_panic_hook();
        ws.install_bug_smasher_panic_hook();

        let caught = std::panic::catch_unwind(|| {
            panic!("synthetic gravitation wasm panic");
        });
        assert!(caught.is_err());

        let parsed: serde_json::Value =
            serde_json::from_str(&ws.drain_bug_smasher_diagnostics_json()).expect("panic drain");
        assert_eq!(parsed["panicCount"], 1);
        assert_eq!(
            parsed["modules"][0]["lastPanicMessage"],
            "synthetic gravitation wasm panic"
        );
    }
}
