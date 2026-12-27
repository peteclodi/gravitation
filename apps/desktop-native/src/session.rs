//! GPU-independent native application session coordinating physics, camera, HUD,
//! adaptive performance guard, JSON settings persistence, audio, and input gestures.
#![allow(clippy::cast_possible_truncation)]

use std::path::PathBuf;

use gravitation_audio::CosmicAudioEngine;
use gravitation_hud::egui;
use gravitation_hud::{
    AdaptivePerformanceGuard, FlightMode, GravitationHud, HudAction, PersistedNativeSettings,
    SpawnPlacementMode,
};
use gravitation_render_wgpu::{CameraRenderView, OrbitCamera, RenderQualitySettings};
use gravitation_sim::gravitation_core::units::km_to_au;
use gravitation_sim::gravitation_core::{BodyKind, ScenarioKind, SimEvent, Vec3 as SimVec3};
use gravitation_sim::{
    dock_catalog, scenario_descriptor, ChallengeTracker, SimRuntime, SpaceshipInput,
    SpaceshipTelemetry, AUTO_ZOOM_STANDOFF_KM,
};

use crate::bug_smasher::{DesktopBugSmasher, SimulationStateSnapshot};
use crate::interaction::{
    compute_slingshot_velocity_and_preview, extract_preview_world_points,
    intersect_horizontal_plane, pick_body_at_ndc, preview_color_for_classification, screen_to_ndc,
    MultiTouchTracker, DRAG_THRESHOLD_PX,
};
use crate::updater::UpdateManager;

/// Held desktop keyboard flight keys for Spaceship mode.
#[derive(Debug, Default, Copy, Clone)]
#[allow(clippy::struct_excessive_bools)]
pub struct HeldFlightKeys {
    pub forward: bool,
    pub backward: bool,
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub boost: bool,
}

impl HeldFlightKeys {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn to_input(self, touch_fwd: f64, touch_strafe: f64, touch_vert: f64) -> SpaceshipInput {
        let forward =
            (f64::from(self.forward) - f64::from(self.backward) + touch_fwd).clamp(-1.0, 1.0);
        let strafe = (f64::from(self.right) - f64::from(self.left) + touch_strafe).clamp(-1.0, 1.0);
        let vertical = (f64::from(self.up) - f64::from(self.down) + touch_vert).clamp(-1.0, 1.0);
        SpaceshipInput {
            forward,
            strafe,
            vertical,
            boost: self.boost,
        }
    }
}

/// Complete native app state independent of OS windowing & GPU backend.
#[derive(Debug)]
#[allow(clippy::struct_excessive_bools)]
pub struct AppSession {
    pub runtime: SimRuntime,
    pub orbit_camera: OrbitCamera,
    pub hud: GravitationHud,
    pub challenges: ChallengeTracker,
    pub perf_guard: AdaptivePerformanceGuard,
    pub audio: CosmicAudioEngine,
    pub quality: RenderQualitySettings,
    baseline_quality: RenderQualitySettings,
    settings_path: Option<PathBuf>,
    pub last_ship_telemetry: SpaceshipTelemetry,
    pub held_keys: HeldFlightKeys,

    pub cursor_px: (f64, f64),
    pub left_down: bool,
    pub right_down: bool,
    press_start_px: (f64, f64),
    pressed_body_id: Option<u64>,
    pub dragging_body_id: Option<u64>,
    drag_plane_z: f64,
    pub auto_orbit_anchor_au: Option<SimVec3>,
    pub slingshot_anchor_au: Option<SimVec3>,
    pub preview_line: Option<(Vec<SimVec3>, [f32; 4])>,
    pub touch_tracker: MultiTouchTracker,
    single_touch_last: Option<(f64, f64)>,

    pub quality_dirty: bool,
    pub cleared_trail_body: Option<u64>,
    pub cleared_all_trails: bool,
    pub gpu_compute_available: bool,
    pub pending_gpu_galaxy_seed: bool,
    pub pending_gpu_particle_clear: bool,
    pub pending_open_log_folder: bool,
    pub pending_visual_events: Vec<SimEvent>,
    pub sim_time_sec: f32,
    pub updater: UpdateManager,
    pub bug_smasher: DesktopBugSmasher,
    pub exit_requested: bool,
    pub space_pan_held: bool,
}

impl AppSession {
    pub fn new(initial_quality: RenderQualitySettings, settings_path: Option<PathBuf>) -> Self {
        let baseline_quality = initial_quality.clone();
        let mut quality = initial_quality;
        let mut hud = GravitationHud::new();
        let mut challenges = ChallengeTracker::new();
        let mut orbit_camera = OrbitCamera::new(18.0);
        let mut runtime = SimRuntime::new(hud.state.active_scenario);
        let mut perf_guard = AdaptivePerformanceGuard::new();
        let mut audio = CosmicAudioEngine::new();

        if let Some(ref path) = settings_path {
            if let Some(saved) = PersistedNativeSettings::load_from_path(path) {
                saved.apply_to_quality(&mut quality);
                orbit_camera.invert_controls = saved.invert_controls;
                runtime
                    .spaceship_mut()
                    .set_invert_controls(saved.invert_controls);
                hud.state.invert_controls = saved.invert_controls;
                hud.state.audio_muted = saved.audio_muted;
                hud.state.auto_downgraded = saved.auto_downgraded;
                challenges.load_completed_keys(&saved.completed_challenges);
                perf_guard.set_auto_downgraded(saved.auto_downgraded);
                audio.set_muted(saved.audio_muted);
            }
        }

        let desc = scenario_descriptor(hud.state.active_scenario);
        orbit_camera.distance_au = desc.default_camera_distance_au;
        hud.state.days_per_second = desc.default_time_warp_days_per_sec;
        hud.state.relativity_mode = desc.default_relativity_mode;
        hud.state.speed_of_light_scale = desc.default_c_scale;
        runtime.set_max_particles(quality.max_particles);

        let last_ship_telemetry =
            idle_ship_telemetry(runtime.spaceship().cruise_speed_au_per_sec());

        let mut updater = UpdateManager::new();
        updater.set_android_ipc_dir(
            settings_path
                .as_deref()
                .and_then(std::path::Path::parent)
                .map(std::path::Path::to_path_buf),
        );
        hud.state
            .update
            .current_version
            .clone_from(&updater.local_identity().app_version);
        hud.state.update.current_short_sha = updater.local_identity().short_sha();
        hud.state
            .update
            .current_built_at
            .clone_from(&updater.local_identity().built_at);

        let bug_smasher = DesktopBugSmasher::from_env(updater.local_identity().clone());
        hud.state.bug_reporter_enabled = bug_smasher.is_configured();

        Self {
            runtime,
            orbit_camera,
            hud,
            challenges,
            perf_guard,
            audio,
            quality,
            baseline_quality,
            settings_path,
            last_ship_telemetry,
            held_keys: HeldFlightKeys::default(),
            cursor_px: (0.0, 0.0),
            left_down: false,
            right_down: false,
            press_start_px: (0.0, 0.0),
            pressed_body_id: None,
            dragging_body_id: None,
            drag_plane_z: 0.0,
            auto_orbit_anchor_au: None,
            slingshot_anchor_au: None,
            preview_line: None,
            touch_tracker: MultiTouchTracker::default(),
            single_touch_last: None,
            quality_dirty: false,
            cleared_trail_body: None,
            cleared_all_trails: false,
            gpu_compute_available: false,
            pending_gpu_galaxy_seed: false,
            pending_gpu_particle_clear: false,
            pending_open_log_folder: false,
            pending_visual_events: Vec::new(),
            sim_time_sec: 0.0,
            updater,
            bug_smasher,
            exit_requested: false,
            space_pan_held: false,
        }
    }

    /// Replaces the session's [`DesktopBugSmasher`] (for tests or platform overrides such as Android).
    pub fn set_bug_smasher(&mut self, bug_smasher: DesktopBugSmasher) {
        self.hud.state.bug_reporter_enabled = bug_smasher.is_configured();
        self.bug_smasher = bug_smasher;
    }

    /// Captures a structured snapshot of live simulation and renderer state for bug reports.
    pub fn simulation_state_snapshot(&self) -> SimulationStateSnapshot {
        let camera_mode = if self.runtime.spaceship().is_active() {
            "Spaceship"
        } else {
            "Orbit"
        };
        SimulationStateSnapshot {
            body_count: self.runtime.body_count(),
            sim_time_days: self.runtime.time_days(),
            relativity_mode: format!("{:?}", self.hud.state.relativity_mode),
            camera_mode: camera_mode.to_owned(),
            quality_tier: self.quality.tier.label().to_owned(),
            gpu_backend: self.bug_smasher.gpu_backend().to_owned(),
            scenario: scenario_descriptor(self.hud.state.active_scenario)
                .title
                .to_owned(),
            paused: self.hud.state.paused,
            days_per_second: self.hud.state.days_per_second,
        }
    }

    /// Serializes live simulation & renderer state into JSON for Bug Smasher custom state attachment.
    pub fn simulation_state_json(&self) -> serde_json::Value {
        self.simulation_state_snapshot().to_json_value()
    }

    /// Opens the Bug Smasher capture modal, attaches fresh diagnostics, and requests a framebuffer PNG.
    pub fn open_bug_report(&mut self) -> bool {
        if !self.bug_smasher.is_configured() {
            return false;
        }
        let state_json = self.simulation_state_json();
        let _ = self.bug_smasher.attach_default_diagnostics(&state_json);
        self.bug_smasher.open_modal()
    }

    pub fn active_camera_view(&self, aspect: f32) -> CameraRenderView {
        if self.runtime.spaceship().is_active() {
            CameraRenderView::from_spaceship(
                self.runtime.spaceship(),
                aspect,
                55.0_f32.to_radians(),
            )
        } else {
            self.orbit_camera.to_render_view(aspect)
        }
    }

    pub fn save_settings(&self) {
        if let Some(ref path) = self.settings_path {
            let persisted = PersistedNativeSettings::from_state(
                &self.quality,
                self.hud.state.invert_controls,
                self.hud.state.audio_muted,
                self.perf_guard.is_auto_downgraded(),
            )
            .with_completed_challenges(self.challenges.completed_keys());
            let _ = persisted.save_to_path(path);
        }
    }

    pub fn step_frame(
        &mut self,
        dt_sec: f32,
        viewport_w: u32,
        viewport_h: u32,
        raw_egui_input: egui::RawInput,
    ) -> (egui::FullOutput, f64) {
        let clamped_dt = dt_sec.clamp(0.0005, 0.1);
        self.sim_time_sec += clamped_dt;

        self.updater.poll();
        self.hud.state.update.phase = self.updater.phase().clone();
        if let Some(msg) = self.updater.take_toast() {
            self.hud.state.push_toast(msg, 4.5);
        }
        if self.updater.exit_requested() {
            self.exit_requested = true;
        }

        if let Some(msg) = self.perf_guard.record_frame(clamped_dt, &mut self.quality) {
            let log_msg = format!(
                "QUALITY_GUARD_DOWNGRADE fps={:.1} avg_ms={:.1} -> {}",
                self.perf_guard.fps(),
                self.perf_guard.avg_frame_ms(),
                msg
            );
            crate::diag::log_warn(&log_msg);
            self.bug_smasher.log_breadcrumb(
                bug_smasher_rust::LogLevel::Warn,
                "perf_guard",
                log_msg,
            );
            self.runtime.set_max_particles(self.quality.max_particles);
            self.hud.state.auto_downgraded = true;
            self.hud.state.push_toast(msg, 5.0);
            self.quality_dirty = true;
            self.save_settings();
        }

        let sim_suspended = self.hud.state.paused
            || self.dragging_body_id.is_some()
            || (self.hud.state.pending_place_kind.is_some()
                && !self.hud.state.rapid_fire_placement);
        let dt_days = if sim_suspended {
            0.0
        } else {
            (self.hud.state.days_per_second * f64::from(clamped_dt)).min(12.0)
        };
        if dt_days > 0.0 {
            let t0 = std::time::Instant::now();
            // Cap CPU physics at 8 ms per frame so high time warp never spirals into a freeze.
            self.runtime.step_realtime(dt_days, 8_000);
            let sim_ms = t0.elapsed().as_secs_f32() * 1000.0;
            let prev = self.hud.state.perf_telemetry.sim_ms;
            self.hud.state.perf_telemetry.sim_ms = if prev <= 0.0 {
                sim_ms
            } else {
                prev * 0.85 + sim_ms * 0.15
            };
            self.hud.state.perf_telemetry.substeps = self.runtime.last_substeps();
        } else {
            self.hud.state.perf_telemetry.substeps = 0;
        }

        // Drain astrophysical events for audio cues, HUD toasts, and challenge tracking.
        let recent_events = self.runtime.drain_recent_events();
        let diag_now = self.runtime.diagnostics_f64();
        let gw_strain_now = diag_now[15].hypot(diag_now[16]);
        let unlocked = self.challenges.update(
            self.runtime.bodies(),
            &recent_events,
            dt_days,
            gw_strain_now,
            self.runtime.spaceship().is_active(),
            self.runtime.spaceship().position(),
        );
        for ev in recent_events {
            self.audio.trigger_event(&ev);
            match ev {
                SimEvent::Merger { .. } => {
                    self.hud
                        .state
                        .push_toast("Cosmic Merger — Nebulae & Protostars Formed!", 3.5);
                }
                SimEvent::RocheDisruption { .. } => {
                    self.hud
                        .state
                        .push_toast("Roche Tidal Disruption — Debris Ring Formed!", 3.5);
                }
                SimEvent::StellarEvolution {
                    to_kind,
                    mass_solar,
                    is_supernova,
                    ..
                } => {
                    let msg = if is_supernova {
                        format!(
                            "Supernova! Collapsed into {} ({mass_solar:.1} Msun)",
                            to_kind.default_name()
                        )
                    } else {
                        format!(
                            "Stellar Ignition! Evolved into {} ({mass_solar:.1} Msun)",
                            to_kind.default_name()
                        )
                    };
                    self.hud.state.push_toast(msg, 4.0);
                }
            }
            self.pending_visual_events.push(ev);
        }

        if !unlocked.is_empty() {
            let first = unlocked[0];
            self.hud
                .state
                .push_toast(format!("Challenge Unlocked: {}!", first.title()), 4.5);
            self.save_settings();
        }

        let aspect = viewport_w.max(1) as f32 / viewport_h.max(1) as f32;
        if self.quality.show_spacetime_grid {
            let ref_dist = self.orbit_camera.distance_au;
            let segs = self.quality.spacetime_grid_segments.clamp(8, 128);
            self.runtime.update_spacetime_grid(
                self.orbit_camera.focus_origin_au,
                (ref_dist * 1.15).max(0.01),
                segs,
                1.35,
            );
        }

        // Step active camera or spaceship.
        let followed_pos = self.orbit_camera.followed_body_id.and_then(|id| {
            self.runtime
                .bodies()
                .iter()
                .find(|b| b.id == id)
                .map(|b| b.position)
        });
        if self.hud.state.flight_mode == FlightMode::Orbit {
            self.orbit_camera.step(f64::from(clamped_dt), followed_pos);
        }

        let origin = if self.runtime.spaceship().is_active() {
            self.runtime.spaceship().position()
        } else {
            self.orbit_camera.focus_origin_au
        };
        self.runtime.sync_render_buffers(origin);

        // Project floating in-world labels for Orbit mode.
        self.hud.floating_labels.clear();
        if self.quality.show_floating_labels && self.hud.state.flight_mode == FlightMode::Orbit {
            let cam = self.active_camera_view(aspect);
            let (vw, vh) = raw_egui_input.screen_rect.map_or_else(
                || {
                    let ppp = self.hud.context().pixels_per_point().max(0.5);
                    (
                        viewport_w.max(1) as f32 / ppp,
                        viewport_h.max(1) as f32 / ppp,
                    )
                },
                |r| (r.width().max(1.0), r.height().max(1.0)),
            );
            let half_fov_tan = (cam.fov_y_rad * 0.5).tan().max(0.05);
            let focal_px = vh / (2.0 * half_fov_tan);
            let mut candidates: Vec<gravitation_sim::LabelCandidate> = Vec::new();
            let mut meta: Vec<gravitation_hud::ProjectedHudLabel> = Vec::new();
            for b in self.runtime.bodies() {
                let rel_d = b.position - cam.origin_au;
                let rel_f = glam::Vec3::new(rel_d.x as f32, rel_d.y as f32, rel_d.z as f32);
                let Some(ndc) = cam.project_rel(rel_f) else {
                    continue;
                };
                let sx = (ndc[0] * 0.5 + 0.5) * vw;
                let sy = (0.5 - ndc[1] * 0.5) * vh;
                if sx < 24.0 || sx > vw - 24.0 || sy < 56.0 || sy > vh - 96.0 {
                    continue;
                }
                let entry = gravitation_sim::catalog_entry(b.kind);
                let mass_str = if b.mass >= 0.01 {
                    format!("{:.1} Msun", b.mass)
                } else if b.mass > 0.0 {
                    format!("{:.1} Mearth", b.mass / 3.003_489_6e-6)
                } else {
                    "probe".to_owned()
                };
                #[allow(clippy::cast_sign_loss)]
                let temp_k = b.effective_temp_k.clamp(0.0, f64::from(u32::MAX)) as u32;
                let habitable =
                    b.kind == BodyKind::Earth && (273.0..=373.0).contains(&b.effective_temp_k);
                let cam_dist_au = f64::from((rel_f - cam.eye_rel).length().max(1e-6));
                let disp_r = gravitation_sim::compute_exhibit_radius_au(
                    b.kind,
                    b.radius,
                    cam.reference_distance_au,
                );
                let screen_radius_px = ((disp_r / cam_dist_au) as f32) * focal_px;
                candidates.push(gravitation_sim::LabelCandidate {
                    id: b.id,
                    kind: b.kind,
                    rel_pos: [rel_d.x, rel_d.y, rel_d.z],
                    mass_solar: b.mass,
                    cam_dist_au,
                    screen_x: sx,
                    screen_y: sy,
                    screen_radius_px,
                });
                meta.push(gravitation_hud::ProjectedHudLabel {
                    short_name: entry.short_name.to_owned(),
                    mass_str,
                    temp_k,
                    accent_rgb: entry.accent_rgb,
                    habitable,
                    detail_level: gravitation_sim::LabelDetailLevel::Minimal,
                    screen_x: sx,
                    screen_y: sy,
                });
            }
            for item in gravitation_sim::filter_projected_labels(
                &candidates,
                self.hud.state.selected_body_id,
                self.orbit_camera.followed_body_id,
                16,
            ) {
                let mut lbl = meta[item.candidate_index].clone();
                lbl.detail_level = item.detail_level;
                self.hud.floating_labels.push(lbl);
            }
        }

        // Run HUD frame and capture virtual touch thrust.
        self.hud.state.bug_reporter_enabled = self.bug_smasher.is_configured();
        let runtime_state_json = if self.bug_smasher.is_configured() {
            Some(self.simulation_state_json())
        } else {
            None
        };
        let fps = self.perf_guard.fps();
        let challenge_snapshot = self.challenges.snapshot();
        let hud_t0 = std::time::Instant::now();
        let bug_smasher = &mut self.bug_smasher;
        let hud_out = self.hud.run_frame_with_overlay(
            raw_egui_input,
            clamped_dt,
            &self.runtime,
            &self.last_ship_telemetry,
            &self.quality,
            &challenge_snapshot,
            fps,
            |ctx| {
                if let Some(ref state_json) = runtime_state_json {
                    let _ = bug_smasher.show_egui(ctx, state_json);
                }
            },
        );
        let hud_ms = hud_t0.elapsed().as_secs_f32() * 1000.0;
        let prev_hud = self.hud.state.perf_telemetry.hud_ms;
        self.hud.state.perf_telemetry.hud_ms = if prev_hud <= 0.0 {
            hud_ms
        } else {
            prev_hud * 0.85 + hud_ms * 0.15
        };

        if self.runtime.spaceship().is_active() {
            let input = self.held_keys.to_input(
                hud_out.touch_thrust.forward,
                hud_out.touch_thrust.strafe,
                hud_out.touch_thrust.vertical,
            );
            self.last_ship_telemetry = self.runtime.step_spaceship(
                f64::from(clamped_dt),
                input,
                self.orbit_camera.distance_au,
            );
        } else {
            self.last_ship_telemetry =
                idle_ship_telemetry(self.runtime.spaceship().cruise_speed_au_per_sec());
        }

        // Update procedural audio telemetry.
        let diag = self.runtime.diagnostics_f64();
        let gw_strain = diag[15].hypot(diag[16]);
        let throttle = (self.last_ship_telemetry.speed_au_per_sec
            / self.last_ship_telemetry.cruise_speed_au_per_sec.max(1e-4))
        .clamp(0.0, 1.0) as f32;
        self.audio.update_telemetry(
            gw_strain,
            self.last_ship_telemetry.active,
            throttle,
            self.last_ship_telemetry.collision_shield_active,
        );

        for action in hud_out.actions {
            self.apply_hud_action(action);
        }

        // Keep aspect calculation fresh even if camera switched during HUD action.
        let _ = aspect;
        (hud_out.full_output, dt_days)
    }

    #[allow(clippy::needless_pass_by_value)]
    pub fn apply_hud_action(&mut self, action: HudAction) {
        match action {
            HudAction::LoadScenario(kind) => {
                let desc = scenario_descriptor(kind);
                let use_gpu_galaxies = kind == ScenarioKind::CollidingGalaxies
                    && self.gpu_compute_available
                    && self.quality.enable_compute_particles;
                let load_msg = format!(
                    "Loading scenario '{}' (gpu_galaxies={use_gpu_galaxies}, max_particles={})",
                    desc.title, self.quality.max_particles
                );
                crate::diag::log_info(&load_msg);
                self.bug_smasher.log_breadcrumb(
                    bug_smasher_rust::LogLevel::Info,
                    "session",
                    load_msg,
                );
                let budget = if kind == ScenarioKind::CollidingGalaxies {
                    self.quality.max_particles.min(100_000)
                } else {
                    8_000
                };
                self.runtime.set_max_particles(budget);
                self.runtime.set_gpu_galaxy_offload(use_gpu_galaxies);
                self.runtime.load_scenario(kind);
                self.pending_gpu_galaxy_seed = use_gpu_galaxies;
                self.pending_gpu_particle_clear = !use_gpu_galaxies;
                self.runtime
                    .set_relativity_mode(desc.default_relativity_mode);
                self.runtime.set_speed_of_light_scale(desc.default_c_scale);
                self.orbit_camera.focus_origin_au = SimVec3::ZERO;
                self.orbit_camera.followed_body_id = None;
                self.orbit_camera.distance_au = desc.default_camera_distance_au;
                self.orbit_camera.zoom_target_au = None;
                self.hud.state.selected_body_id = None;
                self.hud.state.followed_body_id = None;
                self.hud.state.pending_place_kind = None;
                self.auto_orbit_anchor_au = None;
                self.slingshot_anchor_au = None;
                self.preview_line = None;
                self.pending_visual_events.clear();
                self.cleared_all_trails = true;
                self.challenges.on_scenario_reset();
                self.perf_guard.notify_scene_reset();
                if self.hud.state.flight_mode == FlightMode::Spaceship {
                    self.runtime.spaceship_mut().enter_from_orbit_camera(
                        SimVec3::ZERO,
                        desc.default_camera_distance_au,
                        self.orbit_camera.yaw_rad,
                        self.orbit_camera.pitch_rad,
                    );
                }
            }
            HudAction::ResetScenario => {
                let kind = self.hud.state.active_scenario;
                self.apply_hud_action(HudAction::LoadScenario(kind));
            }
            HudAction::TogglePause => {
                // `paused` already toggled by HUD top bar; nothing extra needed.
            }
            HudAction::SetDaysPerSecond(warp) => {
                self.hud.state.days_per_second = warp.clamp(1e-4, 2_000.0);
                crate::diag::log_info(&format!(
                    "Time warp set to {:.2} d/s",
                    self.hud.state.days_per_second
                ));
            }
            HudAction::ToggleFlightMode => {
                self.space_pan_held = false;
                if self.hud.state.flight_mode == FlightMode::Spaceship {
                    self.runtime.spaceship_mut().enter_from_orbit_camera(
                        self.orbit_camera.focus_origin_au,
                        self.orbit_camera.distance_au,
                        self.orbit_camera.yaw_rad,
                        self.orbit_camera.pitch_rad,
                    );
                    self.hud.state.pending_place_kind = None;
                    self.auto_orbit_anchor_au = None;
                    self.slingshot_anchor_au = None;
                    self.preview_line = None;
                } else {
                    self.runtime.spaceship_mut().exit();
                    self.held_keys.clear();
                }
            }
            HudAction::SelectBody(id) => {
                self.hud.state.selected_body_id = id;
                if let Some(body_id) = id {
                    if let Some(body) = self.runtime.bodies().iter().find(|b| b.id == body_id) {
                        self.orbit_camera.focus_origin_au = body.position;
                    }
                    self.orbit_camera.followed_body_id = Some(body_id);
                    self.hud.state.followed_body_id = Some(body_id);
                }
            }
            HudAction::AutoZoomToBody(id) => {
                if let Some(body) = self.runtime.bodies().iter().find(|b| b.id == id) {
                    let standoff_au = km_to_au(AUTO_ZOOM_STANDOFF_KM).max(body.radius * 3.0);
                    let pos = body.position;
                    self.hud.state.selected_body_id = Some(id);
                    if self.runtime.spaceship().is_active() {
                        self.runtime
                            .spaceship_mut()
                            .warp_near_target(pos, standoff_au);
                    } else {
                        self.orbit_camera
                            .focus_and_zoom_to(pos, Some(id), standoff_au);
                        self.hud.state.followed_body_id = Some(id);
                    }
                }
            }
            HudAction::FollowBody(id) => {
                if let Some(body_id) = id {
                    if let Some(body) = self.runtime.bodies().iter().find(|b| b.id == body_id) {
                        self.orbit_camera.focus_origin_au = body.position;
                    }
                }
                self.orbit_camera.followed_body_id = id;
                self.hud.state.followed_body_id = id;
            }
            HudAction::RemoveBody(id) => {
                let _ = self.runtime.remove_body(id);
                if self.orbit_camera.followed_body_id == Some(id) {
                    self.orbit_camera.followed_body_id = None;
                    self.hud.state.followed_body_id = None;
                }
                if self.hud.state.selected_body_id == Some(id) {
                    self.hud.state.selected_body_id = None;
                }
                self.cleared_trail_body = Some(id);
            }
            HudAction::StartPlacement(_) => {
                self.auto_orbit_anchor_au = None;
                self.slingshot_anchor_au = None;
                self.preview_line = None;
            }
            HudAction::SetPlacementMode(mode) => {
                self.hud.state.placement_mode = mode;
                self.auto_orbit_anchor_au = None;
                self.slingshot_anchor_au = None;
                self.preview_line = None;
            }
            HudAction::SetRapidFirePlacement(enabled) => {
                self.hud.state.rapid_fire_placement = enabled;
            }
            HudAction::SetRelativityMode(mode) => {
                self.runtime.set_relativity_mode(mode);
            }
            HudAction::SetSpeedOfLightScale(scale) => {
                self.runtime.set_speed_of_light_scale(scale);
            }
            HudAction::SetCollisionsEnabled(enabled) => {
                self.runtime.set_collisions_enabled(enabled);
            }
            HudAction::SetRocheEnabled(enabled) => {
                self.runtime.set_roche_enabled(enabled);
            }
            HudAction::SetShowSpacetimeGrid(show) => {
                self.quality.show_spacetime_grid = show;
                self.save_settings();
            }
            HudAction::SetShowOrbitTrails(show) => {
                self.quality.show_orbit_trails = show;
                self.save_settings();
            }
            HudAction::SetShowHabitableZone(show) => {
                self.quality.show_habitable_zone = show;
                self.save_settings();
            }
            HudAction::SetShowFloatingLabels(show) => {
                self.quality.show_floating_labels = show;
                self.save_settings();
            }
            HudAction::SetInvertControls(invert) => {
                self.hud.state.invert_controls = invert;
                self.orbit_camera.invert_controls = invert;
                self.runtime.spaceship_mut().set_invert_controls(invert);
                self.save_settings();
            }
            HudAction::SetAudioMuted(muted) => {
                self.hud.state.audio_muted = muted;
                self.audio.set_muted(muted);
                self.save_settings();
            }
            HudAction::SetQualityTier(tier) => {
                let mut next = RenderQualitySettings::for_tier(tier);
                next.show_spacetime_grid = self.quality.show_spacetime_grid;
                next.show_orbit_trails = self.quality.show_orbit_trails;
                next.show_habitable_zone = self.quality.show_habitable_zone;
                next.show_floating_labels = self.quality.show_floating_labels;
                next.enable_compute_particles =
                    next.enable_compute_particles && self.gpu_compute_available;
                self.quality = next;
                self.runtime.set_max_particles(self.quality.max_particles);
                self.perf_guard.set_auto_downgraded(false);
                self.hud.state.auto_downgraded = false;
                self.quality_dirty = true;
                if self.hud.state.active_scenario == ScenarioKind::CollidingGalaxies {
                    let use_gpu =
                        self.gpu_compute_available && self.quality.enable_compute_particles;
                    self.runtime.set_gpu_galaxy_offload(use_gpu);
                    self.runtime.load_scenario(ScenarioKind::CollidingGalaxies);
                    self.pending_gpu_galaxy_seed = use_gpu;
                    self.pending_gpu_particle_clear = !use_gpu;
                }
                self.save_settings();
            }
            HudAction::SetRenderScale(scale) => {
                let clamped = if scale.is_finite() {
                    scale.clamp(0.5, 1.0)
                } else {
                    1.0
                };
                if (self.quality.render_scale - clamped).abs() > 0.004 {
                    self.quality.render_scale = clamped;
                    self.quality_dirty = true;
                    self.save_settings();
                }
            }
            HudAction::ResetAutoTunedSettings => {
                self.quality = self.baseline_quality.clone();
                self.quality.enable_compute_particles =
                    self.quality.enable_compute_particles && self.gpu_compute_available;
                self.runtime.set_max_particles(self.quality.max_particles);
                self.perf_guard.set_auto_downgraded(false);
                self.hud.state.auto_downgraded = false;
                self.quality_dirty = true;
                if self.hud.state.active_scenario == ScenarioKind::CollidingGalaxies {
                    let use_gpu =
                        self.gpu_compute_available && self.quality.enable_compute_particles;
                    self.runtime.set_gpu_galaxy_offload(use_gpu);
                    self.runtime.load_scenario(ScenarioKind::CollidingGalaxies);
                    self.pending_gpu_galaxy_seed = use_gpu;
                    self.pending_gpu_particle_clear = !use_gpu;
                }
                self.hud
                    .state
                    .push_toast("Restored hardware-detected quality tier", 3.0);
                self.save_settings();
            }
            HudAction::ResetChallenges => {
                self.challenges.reset_progress();
                self.hud.state.push_toast("Challenge progress reset", 2.5);
                self.save_settings();
            }
            HudAction::ZeroBarycenterMomentum => {
                self.runtime.zero_barycenter_momentum();
            }
            HudAction::SetCruiseSpeed(speed) => {
                self.runtime
                    .spaceship_mut()
                    .set_cruise_speed_au_per_sec(speed);
            }
            HudAction::SpaceshipBrake => {
                self.runtime.spaceship_mut().brake();
            }
            HudAction::RecenterOnCenterOfMass => {
                let (cm, min_safe_dist) = self.compute_center_of_mass_au();
                self.orbit_camera.recenter_on(cm, min_safe_dist);
                self.hud.state.followed_body_id = None;
                self.hud
                    .state
                    .push_toast("Recentered on center of mass", 2.0);
            }
            HudAction::SyncLiveSolarSystemDate => {
                let unix_secs = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0.0, |d| d.as_secs_f64());
                let jd_utc = gravitation_sim::gravitation_core::unix_secs_to_julian_date(unix_secs);
                let desc = scenario_descriptor(ScenarioKind::OurSolarSystem);
                self.runtime.set_max_particles(8_000);
                self.runtime.load_solar_system_at_julian_date(jd_utc);
                self.runtime
                    .set_relativity_mode(desc.default_relativity_mode);
                self.runtime.set_speed_of_light_scale(desc.default_c_scale);
                self.hud.state.active_scenario = ScenarioKind::OurSolarSystem;
                self.hud.state.days_per_second = desc.default_time_warp_days_per_sec;
                self.orbit_camera.focus_origin_au = SimVec3::ZERO;
                self.orbit_camera.followed_body_id = None;
                self.orbit_camera.distance_au = desc.default_camera_distance_au;
                self.orbit_camera.zoom_target_au = None;
                self.hud.state.selected_body_id = None;
                self.hud.state.followed_body_id = None;
                self.pending_visual_events.clear();
                self.cleared_all_trails = true;
                self.hud.state.push_toast(
                    format!("Synced Solar System to live JPL ephemeris (JD {jd_utc:.1})"),
                    3.2,
                );
            }
            HudAction::CheckForUpdates => {
                self.updater.check_for_updates_async();
                self.hud.state.update.phase = self.updater.phase().clone();
            }
            HudAction::InstallAvailableUpdate => {
                self.updater.install_available_update_async();
                self.hud.state.update.phase = self.updater.phase().clone();
            }
            HudAction::OpenLogFolder => {
                self.pending_open_log_folder = true;
            }
            HudAction::OpenBugReport => {
                let _ = self.open_bug_report();
            }
        }
    }

    pub fn on_mouse_button(
        &mut self,
        left_button: bool,
        right_button: bool,
        pressed: bool,
        viewport_w: f64,
        viewport_h: f64,
    ) {
        let aspect = (viewport_w.max(1.0) / viewport_h.max(1.0)) as f32;
        let cam = self.active_camera_view(aspect);
        let (ndc_x, ndc_y) =
            screen_to_ndc(self.cursor_px.0, self.cursor_px.1, viewport_w, viewport_h);

        if right_button {
            self.right_down = pressed;
            if pressed {
                self.auto_orbit_anchor_au = None;
                self.slingshot_anchor_au = None;
                self.preview_line = None;
            }
            return;
        }
        if !left_button {
            return;
        }

        if pressed {
            self.left_down = true;
            self.press_start_px = self.cursor_px;
            if self.runtime.spaceship().is_active() || self.space_pan_held {
                return;
            }

            if let Some(place_kind) = self.hud.state.pending_place_kind {
                if let Some(world_pos) = intersect_horizontal_plane(
                    &cam,
                    ndc_x,
                    ndc_y,
                    self.orbit_camera.focus_origin_au.z,
                ) {
                    if self.hud.state.rapid_fire_placement || self.held_keys.boost {
                        let new_id =
                            if self.hud.state.placement_mode == SpawnPlacementMode::FreeDrop {
                                self.runtime
                                    .add_preset_body(place_kind, world_pos, SimVec3::ZERO)
                            } else {
                                self.runtime
                                    .add_body_auto_orbit(place_kind, world_pos, false, true)
                            };
                        self.hud.state.selected_body_id = Some(new_id);
                    } else if matches!(
                        self.hud.state.placement_mode,
                        SpawnPlacementMode::AutoOrbit | SpawnPlacementMode::FreeDrop
                    ) {
                        // Defer adding the body (and its gravity/recoil) until pointer release.
                        self.auto_orbit_anchor_au = Some(world_pos);
                        if self.hud.state.placement_mode == SpawnPlacementMode::FreeDrop {
                            self.update_free_drop_preview(place_kind, world_pos);
                        } else {
                            self.update_auto_orbit_preview(place_kind, world_pos);
                        }
                    } else {
                        self.slingshot_anchor_au = Some(world_pos);
                    }
                }
                return;
            }

            let hit = pick_body_at_ndc(&self.runtime, &cam, ndc_x, ndc_y);
            self.pressed_body_id = hit;
            if let Some(id) = hit {
                self.hud.state.selected_body_id = Some(id);
                if let Some(body) = self.runtime.bodies().iter().find(|b| b.id == id) {
                    self.drag_plane_z = body.position.z;
                }
            }
        } else {
            self.left_down = false;
            if let (Some(anchor), Some(place_kind)) = (
                self.auto_orbit_anchor_au.take(),
                self.hud.state.pending_place_kind,
            ) {
                if matches!(
                    self.hud.state.placement_mode,
                    SpawnPlacementMode::AutoOrbit | SpawnPlacementMode::FreeDrop
                ) {
                    let final_pos =
                        intersect_horizontal_plane(&cam, ndc_x, ndc_y, anchor.z).unwrap_or(anchor);
                    let new_id = if self.hud.state.placement_mode == SpawnPlacementMode::FreeDrop {
                        self.runtime
                            .add_preset_body(place_kind, final_pos, SimVec3::ZERO)
                    } else {
                        self.runtime
                            .add_body_auto_orbit(place_kind, final_pos, false, true)
                    };
                    self.hud.state.selected_body_id = Some(new_id);
                    self.hud.state.pending_place_kind = None;
                    self.preview_line = None;
                    return;
                }
            }
            if let (Some(anchor), Some(place_kind)) = (
                self.slingshot_anchor_au.take(),
                self.hud.state.pending_place_kind,
            ) {
                let drag_world =
                    intersect_horizontal_plane(&cam, ndc_x, ndc_y, anchor.z).unwrap_or(anchor);
                let (launch_vel, _, _) = compute_slingshot_velocity_and_preview(
                    &mut self.runtime,
                    place_kind,
                    anchor,
                    drag_world,
                    self.orbit_camera.distance_au,
                );
                let new_id = self.runtime.add_preset_body(place_kind, anchor, launch_vel);
                self.hud.state.selected_body_id = Some(new_id);
                self.hud.state.pending_place_kind = None;
                self.preview_line = None;
                return;
            }

            self.dragging_body_id = None;
            self.pressed_body_id = None;
        }
    }

    pub fn on_cursor_moved(&mut self, x: f64, y: f64, viewport_w: f64, viewport_h: f64) {
        let dx = x - self.cursor_px.0;
        let dy = y - self.cursor_px.1;
        self.cursor_px = (x, y);

        if self.runtime.spaceship().is_active() {
            if self.left_down || self.right_down {
                self.runtime.spaceship_mut().apply_look_delta(dx, dy);
            }
            return;
        }

        if self.space_pan_held {
            self.orbit_camera.pan_delta(dx, dy, viewport_h);
            self.hud.state.followed_body_id = None;
            return;
        }

        let aspect = (viewport_w.max(1.0) / viewport_h.max(1.0)) as f32;
        let cam = self.active_camera_view(aspect);
        let (ndc_x, ndc_y) = screen_to_ndc(x, y, viewport_w, viewport_h);

        // Live auto-orbit / free-drop preview while positioning (hover or held before release).
        if let Some(place_kind) = self.hud.state.pending_place_kind {
            if matches!(
                self.hud.state.placement_mode,
                SpawnPlacementMode::AutoOrbit | SpawnPlacementMode::FreeDrop
            ) && self.slingshot_anchor_au.is_none()
            {
                let plane_z = self
                    .auto_orbit_anchor_au
                    .map_or(self.orbit_camera.focus_origin_au.z, |a| a.z);
                if let Some(world_pos) = intersect_horizontal_plane(&cam, ndc_x, ndc_y, plane_z) {
                    if self.auto_orbit_anchor_au.is_some() {
                        self.auto_orbit_anchor_au = Some(world_pos);
                    }
                    if self.hud.state.placement_mode == SpawnPlacementMode::FreeDrop {
                        self.update_free_drop_preview(place_kind, world_pos);
                    } else {
                        self.update_auto_orbit_preview(place_kind, world_pos);
                    }
                }
                if self.auto_orbit_anchor_au.is_some() {
                    return;
                }
            }
        }

        // Live slingshot preview with smart circular-orbit magnet.
        if let (Some(anchor), Some(place_kind)) =
            (self.slingshot_anchor_au, self.hud.state.pending_place_kind)
        {
            if let Some(drag_world) = intersect_horizontal_plane(&cam, ndc_x, ndc_y, anchor.z) {
                let (_, class, snapped) = compute_slingshot_velocity_and_preview(
                    &mut self.runtime,
                    place_kind,
                    anchor,
                    drag_world,
                    self.orbit_camera.distance_au,
                );
                let pts = extract_preview_world_points(&self.runtime);
                let color = preview_color_for_classification(class, snapped);
                self.preview_line = Some((pts, color));
            }
            return;
        }

        // Right-drag pans camera focus plane.
        if self.right_down {
            self.orbit_camera.pan_delta(dx, dy, viewport_h);
            self.hud.state.followed_body_id = None;
            return;
        }

        if !self.left_down {
            return;
        }

        // Drag-and-drop an existing body once pointer crosses 6 px threshold.
        if let Some(body_id) = self.dragging_body_id.or(self.pressed_body_id) {
            let moved = (x - self.press_start_px.0).hypot(y - self.press_start_px.1);
            if self.dragging_body_id.is_some() || moved >= DRAG_THRESHOLD_PX {
                self.dragging_body_id = Some(body_id);
                if let Some(world_pos) =
                    intersect_horizontal_plane(&cam, ndc_x, ndc_y, self.drag_plane_z)
                {
                    let auto_reorbit =
                        self.hud.state.placement_mode == SpawnPlacementMode::AutoOrbit;
                    let _ = self
                        .runtime
                        .reposition_body(body_id, world_pos, auto_reorbit, false);
                    self.cleared_trail_body = Some(body_id);
                }
                return;
            }
        }

        self.orbit_camera.orbit_delta(dx, dy);
    }

    pub fn on_mouse_wheel(&mut self, delta_y: f64) {
        if self.runtime.spaceship().is_active() {
            self.runtime
                .spaceship_mut()
                .adjust_cruise_speed_scroll(delta_y);
            return;
        }
        // Select-then-mouse-wheel zoom locks focus onto the selected object.
        if let Some(sel_id) = self.hud.state.selected_body_id {
            if let Some(body) = self.runtime.bodies().iter().find(|b| b.id == sel_id) {
                self.orbit_camera.focus_origin_au = body.position;
                self.orbit_camera.followed_body_id = Some(sel_id);
                self.hud.state.followed_body_id = Some(sel_id);
            }
        }
        self.orbit_camera.zoom_scroll(delta_y);
    }

    pub fn on_touch(
        &mut self,
        id: u64,
        x: f64,
        y: f64,
        phase: TouchPhaseKind,
        viewport_w: f64,
        viewport_h: f64,
    ) {
        match phase {
            TouchPhaseKind::Started => {
                self.touch_tracker.on_start(id, x, y);
                if self.touch_tracker.active_count() == 1 {
                    self.cursor_px = (x, y);
                    self.single_touch_last = Some((x, y));
                    self.on_mouse_button(true, false, true, viewport_w, viewport_h);
                } else {
                    self.left_down = false;
                    self.single_touch_last = None;
                    self.auto_orbit_anchor_au = None;
                    self.slingshot_anchor_au = None;
                    self.preview_line = None;
                }
            }
            TouchPhaseKind::Moved => {
                if self.touch_tracker.active_count() >= 2 {
                    if let Some(pinch) = self.touch_tracker.on_move(id, x, y) {
                        self.orbit_camera.zoom_scroll(pinch.zoom_scroll_delta);
                        if self.orbit_camera.followed_body_id.is_none() {
                            self.orbit_camera
                                .pan_delta(pinch.pan_dx, pinch.pan_dy, viewport_h);
                        }
                    }
                } else {
                    self.touch_tracker.on_move(id, x, y);
                    if self.single_touch_last.is_some() {
                        self.single_touch_last = Some((x, y));
                        self.on_cursor_moved(x, y, viewport_w, viewport_h);
                    }
                }
            }
            TouchPhaseKind::Ended => {
                self.touch_tracker.on_end(id);
                if self.touch_tracker.active_count() == 0 {
                    self.single_touch_last = None;
                    self.on_mouse_button(true, false, false, viewport_w, viewport_h);
                }
            }
        }
    }

    pub fn trigger_dock_shortcut(&mut self, digit_index: usize) {
        let primary: Vec<BodyKind> = dock_catalog()
            .iter()
            .filter(|e| e.dock_primary)
            .map(|e| e.kind)
            .collect();
        if let Some(&kind) = primary.get(digit_index) {
            self.hud.state.pending_place_kind = Some(kind);
            self.auto_orbit_anchor_au = None;
            self.slingshot_anchor_au = None;
            self.preview_line = None;
        }
    }

    pub fn toggle_flight_mode_shortcut(&mut self) {
        self.hud.state.flight_mode = if self.hud.state.flight_mode == FlightMode::Spaceship {
            FlightMode::Orbit
        } else {
            FlightMode::Spaceship
        };
        self.apply_hud_action(HudAction::ToggleFlightMode);
    }

    pub fn zoom_selected_shortcut(&mut self) {
        if let Some(id) = self.hud.state.selected_body_id {
            self.apply_hud_action(HudAction::AutoZoomToBody(id));
        }
    }

    /// Compute mass-weighted barycenter of all bodies and a safe minimum standoff distance.
    pub fn compute_center_of_mass_au(&self) -> (SimVec3, f64) {
        let bodies = self.runtime.bodies();
        if bodies.is_empty() {
            return (SimVec3::ZERO, 0.0);
        }

        let mut total_mass = 0.0;
        let mut weighted_pos = SimVec3::ZERO;
        let mut centroid_pos = SimVec3::ZERO;
        for b in bodies {
            centroid_pos += b.position;
            if b.mass > 0.0 {
                total_mass += b.mass;
                weighted_pos += b.position * b.mass;
            }
        }
        let cm = if total_mass > 0.0 {
            weighted_pos / total_mass
        } else {
            centroid_pos / bodies.len() as f64
        };

        let mut min_safe_dist = 0.0_f64;
        for b in bodies {
            if b.position.distance(cm) < b.radius * 3.0 {
                min_safe_dist = min_safe_dist.max(b.radius * 4.0);
            }
        }
        (cm, min_safe_dist)
    }

    pub fn cancel_or_exit_shortcut(&mut self) {
        if self.hud.state.pending_place_kind.is_some()
            || self.auto_orbit_anchor_au.is_some()
            || self.slingshot_anchor_au.is_some()
        {
            self.hud.state.pending_place_kind = None;
            self.auto_orbit_anchor_au = None;
            self.slingshot_anchor_au = None;
            self.preview_line = None;
        } else if self.hud.state.flight_mode == FlightMode::Spaceship {
            self.hud.state.flight_mode = FlightMode::Orbit;
            self.apply_hud_action(HudAction::ToggleFlightMode);
        }
    }

    fn update_auto_orbit_preview(&mut self, place_kind: BodyKind, world_pos: SimVec3) {
        let found = self
            .runtime
            .compute_auto_orbit_into_scratch(place_kind, world_pos, false);
        let auto = self.runtime.auto_orbit_f64();
        let vel = if found {
            SimVec3::new(auto[1], auto[2], auto[3])
        } else {
            SimVec3::ZERO
        };
        let class = self
            .runtime
            .predict_placement(place_kind, world_pos, vel, 96, found);
        let pts = extract_preview_world_points(&self.runtime);
        let color = preview_color_for_classification(class, found);
        self.preview_line = Some((pts, color));
    }

    fn update_free_drop_preview(&mut self, place_kind: BodyKind, world_pos: SimVec3) {
        let class = self
            .runtime
            .predict_placement(place_kind, world_pos, SimVec3::ZERO, 96, false);
        let pts = extract_preview_world_points(&self.runtime);
        let color = preview_color_for_classification(class, false);
        self.preview_line = Some((pts, color));
    }
}

/// Platform-neutral touch lifecycle enum used by `AppSession::on_touch`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum TouchPhaseKind {
    Started,
    Moved,
    Ended,
}

fn idle_ship_telemetry(cruise_speed_au_per_sec: f64) -> SpaceshipTelemetry {
    SpaceshipTelemetry {
        active: false,
        speed_km_s: 0.0,
        speed_au_per_sec: 0.0,
        cruise_speed_au_per_sec,
        yaw_deg: 0.0,
        pitch_deg: 0.0,
        local_time_dilation: 1.0,
        nearest_body_name: None,
        nearest_distance_km: None,
        collision_shield_active: false,
        shielded_body_name: None,
        radar_contacts: Vec::new(),
    }
}
