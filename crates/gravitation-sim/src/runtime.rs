//! Shared simulation runtime uniting `gravitation-core`, bound planetary rings,
//! retarded-time GW ripples, Roche/merger particle pools, spaceship flight state,
//! and pre-allocated flat render buffers.
#![allow(clippy::cast_possible_truncation)]

use gravitation_core::units::{G, SATURN_RADIUS_AU};
use gravitation_core::{
    build_solar_system_at_julian_date, compute_auto_orbit_velocity, gravitational_potential_at,
    quadrupole_strain_components, Body, BodyKind, OrbitClassification, PhysicsConfig,
    RelativityMode, ScenarioKind, SimEvent, Simulation, Vec3,
};

use crate::catalog::build_spaceship_obstacles;
use crate::codes::encode_body_kind;
use crate::gw::{GwHistoryRing, GwSample, GW_HISTORY_CAPACITY};
use crate::particles::{
    TestParticleCloud, MAX_DEFAULT_PARTICLES, PARTICLE_STRIDE, SATURN_AXIAL_TILT_RAD,
    URANUS_AXIAL_TILT_RAD,
};
use crate::spaceship::{SpaceshipInput, SpaceshipState, SpaceshipTelemetry};

/// Number of `f32` values packed per massive body in `render_f32`.
/// Layout:
/// 0..3:  `rel_x, rel_y, rel_z` (camera-relative `f64 -> f32` floating-origin position in AU)
/// 3:     `radius_au`
/// 4..7:  `vx, vy, vz` (AU / day)
/// 7:     `mass_solar`
/// 8:     `effective_temp_k`
/// 9:     `proper_time_rate` (`d(tau)/dt`)
/// 10:    `luminosity_solar`
/// 11:    `kind_code` (`BodyKind` numeric ID)
/// 12:    `spin_phase_rad`
/// 13:    `magnetic_tilt_rad`
/// 14:    `capture_radius_au`
/// 15:    `proper_time_days`
pub const BODY_STRIDE: usize = 16;

/// Number of `f64` values packed per discrete event in `events_f64`.
/// Layout:
/// 0:     `kind_code` (`1.0` = `Merger`, `2.0` = `RocheDisruption`)
/// 1:     `id1` (`survivor_id` / `primary_id`)
/// 2:     `id2` (`absorbed_id` / `disrupted_id`)
/// 3..6:  `x, y, z`
/// 6..9:  `vx, vy, vz` (zeros for Merger)
/// 9:     `val1` (`impact_energy` / `mass`)
/// 10:    `val2` (`ejecta_mass` / `roche_radius_au`)
pub const EVENT_STRIDE: usize = 11;

/// Number of `f64` values in `diagnostics_f64`.
/// Layout:
/// `time_days, kinetic_energy, potential_energy, total_energy,
///  px, py, pz, lx, ly, lz, bx, by, bz, total_mass, rel_energy_drift, h_plus, h_cross`
pub const DIAGNOSTICS_LEN: usize = 17;

/// Number of `f64` values in `auto_orbit_f64`.
/// Layout: `[parent_id, vx, vy, vz, circular_speed, recoil_vx, recoil_vy, recoil_vz]`
pub const AUTO_ORBIT_LEN: usize = 8;

/// Number of `f64` values in `preview_elements_f64`.
/// Layout: `[parent_id, a_au, eccentricity, period_days, periapsis_au, apoapsis_au, specific_energy, hill_radius_au, snapped_flag]`
pub const PREVIEW_ELEMENTS_LEN: usize = 9;

/// Shared simulation runtime used by both `gravitation-wasm` and native `wgpu` apps.
#[derive(Debug)]
pub struct SimRuntime {
    sim: Simulation,
    particles: TestParticleCloud,
    gw_history: GwHistoryRing,
    gw_ringdown_amp: f64,
    gw_ringdown_time: f64,
    spaceship: SpaceshipState,
    recent_events: Vec<SimEvent>,
    render_f32: Vec<f32>,
    body_ids_u32: Vec<u32>,
    spacetime_grid_f32: Vec<f32>,
    spacetime_ripple_f32: Vec<f32>,
    diagnostics_f64: [f64; DIAGNOSTICS_LEN],
    events_f64: Vec<f64>,
    auto_orbit_f64: [f64; AUTO_ORBIT_LEN],
    preview_comoving_f32: Vec<f32>,
    preview_world_f32: Vec<f32>,
    preview_elements_f64: [f64; PREVIEW_ELEMENTS_LEN],
    body_pos_scratch_f64: [f64; 3],
    event_seed: u64,
    skip_cpu_galaxy_particles: bool,
}

impl SimRuntime {
    pub fn new(scenario: ScenarioKind) -> Self {
        let sim = Simulation::from_scenario(scenario, PhysicsConfig::default());
        let mut instance = Self {
            sim,
            particles: TestParticleCloud::new(MAX_DEFAULT_PARTICLES),
            gw_history: GwHistoryRing::new(GW_HISTORY_CAPACITY),
            gw_ringdown_amp: 0.0,
            gw_ringdown_time: 0.0,
            spaceship: SpaceshipState::new(),
            recent_events: Vec::new(),
            render_f32: Vec::new(),
            body_ids_u32: Vec::new(),
            spacetime_grid_f32: Vec::new(),
            spacetime_ripple_f32: Vec::new(),
            diagnostics_f64: [0.0; DIAGNOSTICS_LEN],
            events_f64: Vec::new(),
            auto_orbit_f64: [0.0; AUTO_ORBIT_LEN],
            preview_comoving_f32: Vec::new(),
            preview_world_f32: Vec::new(),
            preview_elements_f64: [0.0; PREVIEW_ELEMENTS_LEN],
            body_pos_scratch_f64: [0.0; 3],
            event_seed: 0xA5A5_5A5A_1234_5678,
            skip_cpu_galaxy_particles: false,
        };
        instance.record_gw_sample();
        instance.spawn_scenario_decorations(scenario);
        instance.sync_render_buffers(Vec3::ZERO);
        instance
    }

    pub fn sim(&self) -> &Simulation {
        &self.sim
    }

    pub fn bodies(&self) -> &[Body] {
        self.sim.bodies()
    }

    pub fn particles(&self) -> &TestParticleCloud {
        &self.particles
    }

    pub fn spaceship(&self) -> &SpaceshipState {
        &self.spaceship
    }

    pub fn spaceship_mut(&mut self) -> &mut SpaceshipState {
        &mut self.spaceship
    }

    pub fn gw_ringdown_amp(&self) -> f64 {
        self.gw_ringdown_amp
    }

    pub fn recent_events(&self) -> &[SimEvent] {
        &self.recent_events
    }

    pub fn drain_recent_events(&mut self) -> Vec<SimEvent> {
        std::mem::take(&mut self.recent_events)
    }

    pub fn step_spaceship(
        &mut self,
        dt_sec: f64,
        input: SpaceshipInput,
        camera_distance_au: f64,
    ) -> SpaceshipTelemetry {
        let obstacles = build_spaceship_obstacles(self.sim.bodies(), camera_distance_au);
        self.spaceship.step(dt_sec, input, &obstacles)
    }

    fn record_gw_sample(&mut self) {
        let diag = self.sim.diagnostics();
        let (h_plus, h_cross) =
            if self.sim.config().relativity_mode == RelativityMode::PostNewtonianFull {
                quadrupole_strain_components(self.sim.bodies(), self.sim.config().effective_c())
            } else {
                (0.0, 0.0)
            };
        self.gw_history.push(GwSample {
            time_days: self.sim.time_days(),
            h_plus,
            h_cross,
            cx: diag.barycenter.x,
            cy: diag.barycenter.y,
        });
    }

    pub fn load_scenario(&mut self, kind: ScenarioKind) {
        self.sim = Simulation::from_scenario(kind, self.sim.config().clone());
        self.events_f64.clear();
        self.recent_events.clear();
        self.particles.clear();
        self.gw_history.clear();
        self.gw_ringdown_amp = 0.0;
        self.gw_ringdown_time = 0.0;
        self.record_gw_sample();
        self.spawn_scenario_decorations(kind);
        self.sync_render_buffers(Vec3::ZERO);
    }

    /// Rebuild `OurSolarSystem` at a specific Julian Date using NASA JPL Standish (1992) ephemeris.
    pub fn load_solar_system_at_julian_date(&mut self, jd_utc: f64) {
        let bodies = build_solar_system_at_julian_date(jd_utc);
        self.sim = Simulation::from_bodies(bodies, self.sim.config().clone());
        self.events_f64.clear();
        self.recent_events.clear();
        self.particles.clear();
        self.gw_history.clear();
        self.gw_ringdown_amp = 0.0;
        self.gw_ringdown_time = 0.0;
        self.record_gw_sample();
        self.spawn_scenario_decorations(ScenarioKind::OurSolarSystem);
        self.sync_render_buffers(Vec3::ZERO);
    }

    fn spawn_scenario_decorations(&mut self, kind: ScenarioKind) {
        if kind == ScenarioKind::OurSolarSystem {
            let saturn = self
                .sim
                .bodies()
                .iter()
                .find(|b| b.kind == BodyKind::Saturn)
                .map(|b| (b.id, b.position, b.velocity, b.mass));
            if let Some((id, pos, vel, mass)) = saturn {
                self.particles.spawn_bound_ring(
                    id,
                    pos,
                    vel,
                    mass,
                    SATURN_RADIUS_AU * 1.24,
                    SATURN_RADIUS_AU * 2.35,
                    SATURN_AXIAL_TILT_RAD,
                    2_400,
                    0.15,
                    0x5A70_9001,
                );
            }
            let uranus = self
                .sim
                .bodies()
                .iter()
                .find(|b| b.kind == BodyKind::Uranus)
                .map(|b| (b.id, b.position, b.velocity, b.mass));
            if let Some((id, pos, vel, mass)) = uranus {
                self.particles.spawn_uranus_rings(
                    id,
                    pos,
                    vel,
                    mass,
                    URANUS_AXIAL_TILT_RAD,
                    420,
                    0x000A_9777,
                );
            }
        } else if kind == ScenarioKind::CollidingGalaxies && !self.skip_cpu_galaxy_particles {
            let cores: Vec<(Vec3, Vec3, f64)> = self
                .sim
                .bodies()
                .iter()
                .take(2)
                .map(|b| (b.position, b.velocity, b.mass))
                .collect();
            if cores.len() == 2 {
                // Ensure room for dense colliding spiral disks up to particle budget (capped 30k).
                let per_galaxy = (self.particles.max_particles() / 2).clamp(1_500, 15_000);
                self.particles.spawn_spiral_galaxy(
                    cores[0].0,
                    cores[0].1,
                    cores[0].2,
                    9.5,
                    0.38,
                    0.18,
                    per_galaxy,
                    0.0,
                    0x6A1A_0001,
                );
                self.particles.spawn_spiral_galaxy(
                    cores[1].0,
                    cores[1].1,
                    cores[1].2,
                    7.8,
                    -0.52,
                    0.42,
                    per_galaxy,
                    0.55,
                    0x6A1A_0002,
                );
            }
        }
    }

    pub fn set_max_particles(&mut self, max_particles: usize) {
        self.particles.set_max_particles(max_particles);
    }

    pub fn set_gpu_galaxy_offload(&mut self, enabled: bool) {
        self.skip_cpu_galaxy_particles = enabled;
    }

    pub fn last_substeps(&self) -> usize {
        self.sim.last_substeps()
    }

    pub fn step(&mut self, dt_days: f64) {
        self.step_bounded(dt_days, 256);
    }

    /// Bounded simulation step capping adaptive IAS15 substeps per frame.
    pub fn step_bounded(&mut self, dt_days: f64, max_substeps: usize) {
        let actual_dt = self.sim.step_bounded(dt_days, max_substeps);
        self.post_step(actual_dt);
    }

    /// Real-time budgeted simulation step bounded by a wall-clock microsecond cap.
    pub fn step_realtime(&mut self, dt_days: f64, max_wall_us: u64) {
        let actual_dt = self.sim.step_realtime(dt_days, 128, max_wall_us);
        self.post_step(actual_dt);
    }

    fn post_step(&mut self, actual_dt: f64) {
        self.particles.step_verlet(self.sim.bodies(), actual_dt);
        self.record_gw_sample();

        for ev in self.sim.drain_events() {
            self.event_seed = self.event_seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
            match ev {
                SimEvent::Merger {
                    survivor_id,
                    absorbed_id,
                    position,
                    impact_energy,
                    ejecta_mass,
                } => {
                    let surv_vel = self
                        .sim
                        .bodies()
                        .iter()
                        .find(|b| b.id == survivor_id)
                        .map_or(Vec3::ZERO, |b| b.velocity);

                    self.gw_ringdown_amp = (self.gw_ringdown_amp
                        + (impact_energy.sqrt() * 25.0).clamp(0.15, 1.0))
                    .min(1.5);
                    self.gw_ringdown_time = self.sim.time_days();

                    self.events_f64.extend_from_slice(&[
                        1.0,
                        survivor_id as f64,
                        absorbed_id as f64,
                        position.x,
                        position.y,
                        position.z,
                        surv_vel.x,
                        surv_vel.y,
                        surv_vel.z,
                        impact_energy,
                        ejecta_mass,
                    ]);
                    let spread_speed = (impact_energy.sqrt() * 0.35).clamp(0.008, 0.095);
                    let ejecta_count = (self.particles.max_particles() / 6).clamp(320, 1_600);
                    self.particles.spawn_debris_burst(
                        position,
                        surv_vel,
                        spread_speed,
                        ejecta_count,
                        1.0,
                        self.event_seed,
                    );
                }
                SimEvent::RocheDisruption {
                    primary_id,
                    disrupted_id,
                    position,
                    velocity,
                    mass,
                    roche_radius_au,
                } => {
                    self.events_f64.extend_from_slice(&[
                        2.0,
                        primary_id as f64,
                        disrupted_id as f64,
                        position.x,
                        position.y,
                        position.z,
                        velocity.x,
                        velocity.y,
                        velocity.z,
                        mass,
                        roche_radius_au,
                    ]);
                    let primary = self
                        .sim
                        .bodies()
                        .iter()
                        .find(|b| b.id == primary_id)
                        .map(|b| (b.position, b.velocity, b.mass));
                    if let Some((p_pos, p_vel, p_mass)) = primary {
                        let stream_count = (self.particles.max_particles() / 4).clamp(450, 2_400);
                        self.particles.spawn_tidal_stream(
                            p_pos,
                            p_vel,
                            p_mass,
                            position,
                            velocity,
                            roche_radius_au,
                            stream_count,
                            self.event_seed,
                        );
                    }
                }
                SimEvent::StellarEvolution {
                    body_id,
                    from_kind,
                    to_kind,
                    position,
                    mass_solar,
                    is_supernova,
                } => {
                    self.events_f64.extend_from_slice(&[
                        3.0,
                        body_id as f64,
                        f64::from(encode_body_kind(from_kind)),
                        position.x,
                        position.y,
                        position.z,
                        f64::from(encode_body_kind(to_kind)),
                        mass_solar,
                        if is_supernova { 1.0 } else { 0.0 },
                        0.0,
                        0.0,
                    ]);
                    if is_supernova {
                        self.gw_ringdown_amp = 1.5;
                        self.gw_ringdown_time = self.sim.time_days();
                        let burst = (self.particles.max_particles() / 4).clamp(600, 2_400);
                        self.particles.spawn_debris_burst(
                            position,
                            Vec3::ZERO,
                            0.085,
                            burst,
                            1.0,
                            self.event_seed,
                        );
                    }
                }
            }
            self.recent_events.push(ev);
        }
    }

    pub fn add_preset_body(&mut self, kind: BodyKind, position: Vec3, velocity: Vec3) -> u64 {
        let id = self.sim.add_preset_body(kind, position, velocity);
        self.maybe_spawn_saturn_ring(kind, id);
        id
    }

    pub fn add_body_auto_orbit(
        &mut self,
        kind: BodyKind,
        position: Vec3,
        retrograde: bool,
        balance_recoil: bool,
    ) -> u64 {
        let (id, _) =
            self.sim
                .add_body_auto_orbit(kind, position, retrograde, Vec3::UNIT_Z, balance_recoil);
        self.maybe_spawn_saturn_ring(kind, id);
        id
    }

    fn maybe_spawn_saturn_ring(&mut self, kind: BodyKind, id: u64) {
        if kind == BodyKind::Saturn {
            if let Some(sat) = self.sim.bodies().iter().find(|b| b.id == id) {
                self.event_seed = self.event_seed.wrapping_add(1337);
                self.particles.spawn_bound_ring(
                    sat.id,
                    sat.position,
                    sat.velocity,
                    sat.mass,
                    SATURN_RADIUS_AU * 1.24,
                    SATURN_RADIUS_AU * 2.35,
                    SATURN_AXIAL_TILT_RAD,
                    1_600,
                    0.15,
                    self.event_seed,
                );
            }
        } else if kind == BodyKind::Uranus {
            if let Some(ura) = self.sim.bodies().iter().find(|b| b.id == id) {
                self.event_seed = self.event_seed.wrapping_add(1977);
                self.particles.spawn_uranus_rings(
                    ura.id,
                    ura.position,
                    ura.velocity,
                    ura.mass,
                    URANUS_AXIAL_TILT_RAD,
                    360,
                    self.event_seed,
                );
            }
        }
    }

    pub fn remove_body(&mut self, id: u64) -> bool {
        self.sim.remove_body(id)
    }

    pub fn reposition_body(
        &mut self,
        id: u64,
        position: Vec3,
        auto_reorbit: bool,
        retrograde: bool,
    ) -> bool {
        self.sim
            .reposition_body(id, position, auto_reorbit, retrograde, Vec3::UNIT_Z)
    }

    pub fn set_relativity_mode(&mut self, mode: RelativityMode) {
        self.sim.config_mut().relativity_mode = mode;
    }

    pub fn set_speed_of_light_scale(&mut self, scale: f64) {
        self.sim.config_mut().speed_of_light_scale = scale.clamp(1e-4, 100.0);
    }

    pub fn set_collisions_enabled(&mut self, enabled: bool) {
        self.sim.config_mut().enable_collisions = enabled;
    }

    pub fn set_roche_enabled(&mut self, enabled: bool) {
        self.sim.config_mut().enable_roche_disruption = enabled;
    }

    pub fn zero_barycenter_momentum(&mut self) {
        self.sim.zero_barycenter_momentum();
    }

    pub fn body_count(&self) -> usize {
        self.sim.bodies().len()
    }

    pub fn particle_count(&self) -> usize {
        self.particles.len()
    }

    pub fn time_days(&self) -> f64 {
        self.sim.time_days()
    }

    /// Pack floating-origin body states, IDs, particles, and system diagnostics into
    /// pre-allocated flat buffers for zero-copy GPU uploads.
    pub fn sync_render_buffers(&mut self, origin: Vec3) {
        let bodies = self.sim.bodies();
        let c = self.sim.config().effective_c();
        let t = self.sim.time_days();
        let two_pi = 2.0 * std::f64::consts::PI;

        self.render_f32.resize(bodies.len() * BODY_STRIDE, 0.0);
        self.body_ids_u32.resize(bodies.len(), 0);

        for (i, b) in bodies.iter().enumerate() {
            let rel = b.position - origin;
            let spin_phase = if b.spin_period_days > 0.0 {
                ((t / b.spin_period_days).fract() * two_pi) as f32
            } else {
                0.0
            };
            let base = i * BODY_STRIDE;
            self.render_f32[base] = rel.x as f32;
            self.render_f32[base + 1] = rel.y as f32;
            self.render_f32[base + 2] = rel.z as f32;
            self.render_f32[base + 3] = b.radius as f32;
            self.render_f32[base + 4] = b.velocity.x as f32;
            self.render_f32[base + 5] = b.velocity.y as f32;
            self.render_f32[base + 6] = b.velocity.z as f32;
            self.render_f32[base + 7] = b.mass as f32;
            self.render_f32[base + 8] = b.effective_temp_k as f32;
            self.render_f32[base + 9] = b.proper_time_rate as f32;
            self.render_f32[base + 10] = b.luminosity_solar as f32;
            self.render_f32[base + 11] = f32::from(encode_body_kind(b.kind));
            self.render_f32[base + 12] = spin_phase;
            self.render_f32[base + 13] = b.magnetic_tilt_rad as f32;
            self.render_f32[base + 14] = b.effective_capture_radius(c) as f32;
            self.render_f32[base + 15] = b.proper_time as f32;
            self.body_ids_u32[i] = u32::try_from(b.id).unwrap_or(u32::MAX);
        }

        self.particles.sync_render_buffer(origin);

        let diag = self.sim.diagnostics();
        let (h_plus, h_cross) = quadrupole_strain_components(bodies, c);
        self.diagnostics_f64 = [
            diag.time_days,
            diag.kinetic_energy,
            diag.potential_energy,
            diag.total_energy,
            diag.linear_momentum.x,
            diag.linear_momentum.y,
            diag.linear_momentum.z,
            diag.angular_momentum.x,
            diag.angular_momentum.y,
            diag.angular_momentum.z,
            diag.barycenter.x,
            diag.barycenter.y,
            diag.barycenter.z,
            diag.total_mass,
            diag.relative_energy_drift,
            h_plus,
            h_cross,
        ];
    }

    /// Evaluate a smooth `(segments + 1)^2` spacetime curvature well heightfield
    /// including causal retarded-time quadrupole gravitational-wave ripples and merger ringdown.
    pub fn update_spacetime_grid(
        &mut self,
        center: Vec3,
        half_extent_au: f64,
        segments: usize,
        gw_ripple_amp: f64,
    ) {
        let side = segments.max(2) + 1;
        let total = side * side;
        self.spacetime_grid_f32.resize(total, 0.0);
        self.spacetime_ripple_f32.clear();
        self.spacetime_ripple_f32.resize(total, 0.0);

        let bodies = self.sim.bodies();
        let c = self.sim.config().effective_c();
        let step = (2.0 * half_extent_au) / (side - 1) as f64;
        let x_start = center.x - half_extent_au;
        let y_start = center.y - half_extent_au;
        let t = self.sim.time_days();

        let (src_cx, src_cy) = self
            .gw_history
            .newest()
            .map_or((center.x, center.y), |s| (s.cx, s.cy));
        let span_days = self.gw_history.span_days();
        let c_scale_factor = self
            .sim
            .config()
            .speed_of_light_scale
            .clamp(0.02, 1.0)
            .sqrt();
        let v_wave = if self.gw_history.len() >= 2 && span_days > 0.0 {
            ((half_extent_au * 1.35) / span_days.max(1e-5)) * c_scale_factor
        } else {
            half_extent_au * 10.0 * c_scale_factor
        };
        let ringdown_front = (t - self.gw_ringdown_time).max(0.0) * v_wave;
        let ringdown_active = self.gw_ringdown_amp > 1e-4 && ringdown_front <= half_extent_au * 2.5;
        let k_ring = 2.0 * std::f64::consts::PI / (half_extent_au * 0.22).max(1e-6);
        let core_r2 = (half_extent_au * 0.08).powi(2);
        let atten_scale = (half_extent_au * 0.55).max(1e-6);
        let ring_width = (half_extent_au * 0.14).max(1e-6);
        let ring_decay = (-ringdown_front / (half_extent_au * 1.4).max(1e-6)).exp();

        let visual_scale = half_extent_au * 0.22;
        let ref_phi = G * 0.25 / (half_extent_au * 0.35).max(1e-9);
        let emit_ripples = gw_ripple_amp > 1e-5;

        for iy in 0..side {
            let wy = y_start + (iy as f64) * step;
            let ry = wy - src_cy;
            for ix in 0..side {
                let wx = x_start + (ix as f64) * step;
                let rx = wx - src_cx;
                let phi = gravitational_potential_at(bodies, Vec3::new(wx, wy, center.z), c);
                let depth = -visual_scale * (1.0 + (-phi) / ref_phi).ln().min(3.5);

                let ripple_norm = if emit_ripples {
                    let r2 = rx * rx + ry * ry;
                    let r = r2.sqrt().max(1e-12);
                    let inv_r2 = 1.0 / r2.max(1e-24);
                    let cos_2phi = (rx * rx - ry * ry) * inv_r2;
                    let sin_2phi = (2.0 * rx * ry) * inv_r2;

                    let t_ret = t - r / v_wave.max(1e-9);
                    let (h_plus_ret, h_cross_ret) = self.gw_history.sample_at(t_ret);
                    let h_theta = h_plus_ret * cos_2phi + h_cross_ret * sin_2phi;

                    let ringdown_wave = if ringdown_active {
                        let dr = (r - ringdown_front) / ring_width;
                        self.gw_ringdown_amp
                            * ring_decay
                            * (-(dr * dr)).exp()
                            * (cos_2phi * (k_ring * r).sin())
                    } else {
                        0.0
                    };

                    let core_mask = r2 / (r2 + core_r2);
                    let atten = 1.0 / (1.0 + r / atten_scale);
                    ((h_theta * 1.5e11 + ringdown_wave) * gw_ripple_amp).tanh() * core_mask * atten
                } else {
                    0.0
                };

                let idx = iy * side + ix;
                self.spacetime_grid_f32[idx] = (depth + ripple_norm * visual_scale * 0.22) as f32;
                self.spacetime_ripple_f32[idx] = ripple_norm as f32;
            }
        }
    }

    pub fn compute_auto_orbit_into_scratch(
        &mut self,
        kind: BodyKind,
        position: Vec3,
        retrograde: bool,
    ) -> bool {
        let probe = Body::from_preset(0, kind, Vec3::ZERO, Vec3::ZERO);
        if let Some(sol) = compute_auto_orbit_velocity(
            self.sim.bodies(),
            position,
            probe.mass,
            retrograde,
            Vec3::UNIT_Z,
        ) {
            self.auto_orbit_f64 = [
                sol.parent_id as f64,
                sol.velocity.x,
                sol.velocity.y,
                sol.velocity.z,
                sol.circular_speed,
                sol.parent_recoil_delta_v.x,
                sol.parent_recoil_delta_v.y,
                sol.parent_recoil_delta_v.z,
            ];
            true
        } else {
            self.auto_orbit_f64 = [0.0; AUTO_ORBIT_LEN];
            false
        }
    }

    pub fn predict_placement(
        &mut self,
        kind: BodyKind,
        position: Vec3,
        velocity: Vec3,
        num_samples: usize,
        snapped: bool,
    ) -> OrbitClassification {
        let preview = self.sim.predict_placement(
            kind,
            position,
            velocity,
            num_samples.clamp(8, 256),
            None,
            snapped,
        );

        self.preview_comoving_f32.clear();
        self.preview_comoving_f32
            .reserve(preview.comoving_points.len() * 3);
        for p in &preview.comoving_points {
            self.preview_comoving_f32.push(p.x as f32);
            self.preview_comoving_f32.push(p.y as f32);
            self.preview_comoving_f32.push(p.z as f32);
        }

        self.preview_world_f32.clear();
        self.preview_world_f32
            .reserve(preview.world_points.len() * 3);
        for p in &preview.world_points {
            self.preview_world_f32.push(p.x as f32);
            self.preview_world_f32.push(p.y as f32);
            self.preview_world_f32.push(p.z as f32);
        }

        if let Some(el) = preview.elements {
            self.preview_elements_f64 = [
                el.parent_id as f64,
                el.semi_major_axis_au,
                el.eccentricity,
                el.period_days,
                el.periapsis_au,
                el.apoapsis_au,
                el.specific_energy,
                el.hill_radius_au.unwrap_or(-1.0),
                if preview.snapped_to_circular {
                    1.0
                } else {
                    0.0
                },
            ];
        } else {
            self.preview_elements_f64 = [0.0; PREVIEW_ELEMENTS_LEN];
        }

        preview.classification
    }

    pub fn clear_events(&mut self) {
        self.events_f64.clear();
        self.recent_events.clear();
    }

    // Read-only slice accessors shared by WASM zero-copy pointers and native GPU uploads.
    pub fn render_f32(&self) -> &[f32] {
        &self.render_f32
    }

    pub fn body_ids_u32(&self) -> &[u32] {
        &self.body_ids_u32
    }

    pub fn particles_f32(&self) -> &[f32] {
        self.particles.render_f32()
    }

    pub fn spacetime_grid_f32(&self) -> &[f32] {
        &self.spacetime_grid_f32
    }

    pub fn spacetime_ripple_f32(&self) -> &[f32] {
        &self.spacetime_ripple_f32
    }

    pub fn diagnostics_f64(&self) -> &[f64; DIAGNOSTICS_LEN] {
        &self.diagnostics_f64
    }

    pub fn events_f64(&self) -> &[f64] {
        &self.events_f64
    }

    pub fn auto_orbit_f64(&self) -> &[f64; AUTO_ORBIT_LEN] {
        &self.auto_orbit_f64
    }

    pub fn preview_comoving_f32(&self) -> &[f32] {
        &self.preview_comoving_f32
    }

    pub fn preview_world_f32(&self) -> &[f32] {
        &self.preview_world_f32
    }

    pub fn preview_elements_f64(&self) -> &[f64; PREVIEW_ELEMENTS_LEN] {
        &self.preview_elements_f64
    }

    pub fn body_position_f64(&self, id: u64) -> Option<Vec3> {
        self.sim
            .bodies()
            .iter()
            .find(|b| b.id == id)
            .map(|b| b.position)
    }

    pub fn write_body_position_f64(&mut self, id: u64) -> bool {
        if let Some(pos) = self.body_position_f64(id) {
            self.body_pos_scratch_f64 = [pos.x, pos.y, pos.z];
            true
        } else {
            false
        }
    }

    pub fn body_pos_scratch_f64(&self) -> &[f64; 3] {
        &self.body_pos_scratch_f64
    }

    pub fn particle_stride() -> usize {
        PARTICLE_STRIDE
    }
}
