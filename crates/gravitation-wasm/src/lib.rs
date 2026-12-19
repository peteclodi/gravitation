//! Safe WebAssembly SIMD bridge for `gravitation-core`.
//!
//! Exposes pre-allocated flat linear-memory buffers (`f32`/`f64`/`u32`) for zero-copy
//! GPU uploads and zero GC pauses inside the browser render loop.
#![allow(clippy::cast_possible_truncation)]

use gravitation_core::units::{km_to_au, G, SATURN_RADIUS_AU};
use gravitation_core::{
    compute_auto_orbit_velocity, gravitational_potential_at, quadrupole_strain_components, Body,
    BodyKind, OrbitClassification, PhysicsConfig, RelativityMode, ScenarioKind, SimEvent,
    Simulation, Vec3,
};
use wasm_bindgen::prelude::*;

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

/// Number of `f32` values packed per massless ring/debris particle in `particles_f32`.
/// Layout: `rel_x, rel_y, rel_z, temp_norm` (`0` = cold ice, `1` = glowing ejecta).
pub const PARTICLE_STRIDE: usize = 4;

/// Number of `f64` values in `auto_orbit_f64`.
/// Layout: `[parent_id, vx, vy, vz, circular_speed, recoil_vx, recoil_vy, recoil_vz]`
pub const AUTO_ORBIT_LEN: usize = 8;

/// Number of `f64` values in `preview_elements_f64`.
/// Layout: `[parent_id, a_au, eccentricity, period_days, periapsis_au, apoapsis_au, specific_energy, hill_radius_au, snapped_flag]`
pub const PREVIEW_ELEMENTS_LEN: usize = 9;

const MAX_DEFAULT_PARTICLES: usize = 8_000;
const GW_HISTORY_CAPACITY: usize = 256;

/// One retarded-time sample of the system quadrupole strain and barycenter position.
#[derive(Copy, Clone, Debug)]
struct GwSample {
    time_days: f64,
    h_plus: f64,
    h_cross: f64,
    cx: f64,
    cy: f64,
}

/// Fixed-capacity history of quadrupole strain values for causal outgoing GW ripples.
#[derive(Debug)]
struct GwHistoryRing {
    samples: Vec<GwSample>,
    capacity: usize,
}

impl GwHistoryRing {
    fn new(capacity: usize) -> Self {
        Self {
            samples: Vec::with_capacity(capacity),
            capacity: capacity.max(2),
        }
    }

    fn clear(&mut self) {
        self.samples.clear();
    }

    fn push(&mut self, sample: GwSample) {
        if self.samples.len() >= self.capacity {
            self.samples.remove(0);
        }
        self.samples.push(sample);
    }

    fn newest(&self) -> Option<GwSample> {
        self.samples.last().copied()
    }

    fn span_days(&self) -> f64 {
        match (self.samples.first(), self.samples.last()) {
            (Some(oldest), Some(newest)) => (newest.time_days - oldest.time_days).max(0.0),
            _ => 0.0,
        }
    }

    /// Linearly interpolate `(h_plus, h_cross)` at retarded time `t_ret`.
    fn sample_at(&self, t_ret: f64) -> (f64, f64) {
        if self.samples.is_empty() {
            return (0.0, 0.0);
        }
        if self.samples.len() == 1 || t_ret <= self.samples[0].time_days {
            return (self.samples[0].h_plus, self.samples[0].h_cross);
        }
        let last_idx = self.samples.len() - 1;
        if t_ret >= self.samples[last_idx].time_days {
            return (
                self.samples[last_idx].h_plus,
                self.samples[last_idx].h_cross,
            );
        }

        let pos = self.samples.partition_point(|s| s.time_days < t_ret);
        let hi = self.samples[pos];
        let lo = self.samples[pos.saturating_sub(1)];
        let dt = hi.time_days - lo.time_days;
        if dt <= 0.0 {
            return (hi.h_plus, hi.h_cross);
        }
        let alpha = ((t_ret - lo.time_days) / dt).clamp(0.0, 1.0);
        (
            lo.h_plus + (hi.h_plus - lo.h_plus) * alpha,
            lo.h_cross + (hi.h_cross - lo.h_cross) * alpha,
        )
    }
}

fn decode_body_kind(code: u8) -> BodyKind {
    match code {
        0 => BodyKind::BlueGiant,
        1 => BodyKind::Sun,
        2 => BodyKind::RedDwarf,
        3 => BodyKind::WhiteDwarf,
        4 => BodyKind::Jupiter,
        5 => BodyKind::Earth,
        6 => BodyKind::Moon,
        7 => BodyKind::NeutronStar,
        8 => BodyKind::Pulsar,
        9 => BodyKind::BlackHole,
        10 => BodyKind::Mercury,
        11 => BodyKind::Saturn,
        12 => BodyKind::AtomicClockProbe,
        _ => BodyKind::Custom,
    }
}

fn encode_body_kind(kind: BodyKind) -> u8 {
    match kind {
        BodyKind::BlueGiant => 0,
        BodyKind::Sun => 1,
        BodyKind::RedDwarf => 2,
        BodyKind::WhiteDwarf => 3,
        BodyKind::Jupiter => 4,
        BodyKind::Earth => 5,
        BodyKind::Moon => 6,
        BodyKind::NeutronStar => 7,
        BodyKind::Pulsar => 8,
        BodyKind::BlackHole => 9,
        BodyKind::Mercury => 10,
        BodyKind::Saturn => 11,
        BodyKind::AtomicClockProbe => 12,
        BodyKind::Custom => 13,
    }
}

fn decode_relativity_mode(code: u8) -> RelativityMode {
    match code {
        0 => RelativityMode::NewtonianOnly,
        1 => RelativityMode::PostNewtonian1PN,
        _ => RelativityMode::PostNewtonianFull,
    }
}

fn decode_scenario_kind(code: u8) -> ScenarioKind {
    match code {
        0 => ScenarioKind::BlankCosmos,
        2 => ScenarioKind::MassiveVsCompact,
        3 => ScenarioKind::BinaryPulsarInspiral,
        4 => ScenarioKind::JupiterGravityAssist,
        5 => ScenarioKind::EinsteinsRelativityLab,
        6 => ScenarioKind::RocheTidalShredding,
        _ => ScenarioKind::OurSolarSystem,
    }
}

fn encode_orbit_classification(class: OrbitClassification) -> u8 {
    match class {
        OrbitClassification::StableCircular => 0,
        OrbitClassification::BoundEllipse => 1,
        OrbitClassification::UnstableOutsideHillSphere => 2,
        OrbitClassification::EscapeTrajectory => 3,
        OrbitClassification::CollisionCourse => 4,
        OrbitClassification::FreeSpace => 5,
    }
}

/// Deterministic xorshift64 PRNG so particle rings & ejecta need zero external crates.
struct Xorshift64 {
    state: u64,
}

impl Xorshift64 {
    fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    /// Uniform float in `[0, 1)`.
    fn next_f64(&mut self) -> f64 {
        let shifted = self.next_u64() >> 11;
        (shifted as f64) * (1.0 / ((1_u64 << 53) as f64))
    }
}

const SATURN_AXIAL_TILT_RAD: f64 = 0.466; // 26.7 degrees

/// Fast massless test-particle cloud supporting both:
/// 1) Unconditionally stable host-bound planetary rings (Saturn's rings with Cassini gap & 26.7° tilt)
/// 2) Symplectic kick-drift-kick Verlet free particles (Roche streams & merger ejecta).
#[derive(Debug)]
struct TestParticleCloud {
    pos: Vec<f64>,
    vel: Vec<f64>,
    temp_norm: Vec<f32>,
    host_id: Vec<u64>,
    ring_r: Vec<f64>,
    ring_theta: Vec<f64>,
    ring_z: Vec<f64>,
    ring_omega: Vec<f64>,
    ring_tilt: Vec<f64>,
    render_f32: Vec<f32>,
    max_particles: usize,
    acc_scratch: Vec<f64>,
}

impl TestParticleCloud {
    fn new(max_particles: usize) -> Self {
        Self {
            pos: Vec::new(),
            vel: Vec::new(),
            temp_norm: Vec::new(),
            host_id: Vec::new(),
            ring_r: Vec::new(),
            ring_theta: Vec::new(),
            ring_z: Vec::new(),
            ring_omega: Vec::new(),
            ring_tilt: Vec::new(),
            render_f32: Vec::new(),
            max_particles,
            acc_scratch: Vec::new(),
        }
    }

    fn len(&self) -> usize {
        self.temp_norm.len()
    }

    fn clear(&mut self) {
        self.pos.clear();
        self.vel.clear();
        self.temp_norm.clear();
        self.host_id.clear();
        self.ring_r.clear();
        self.ring_theta.clear();
        self.ring_z.clear();
        self.ring_omega.clear();
        self.ring_tilt.clear();
        self.render_f32.clear();
    }

    fn set_max_particles(&mut self, max_particles: usize) {
        self.max_particles = max_particles;
        if self.len() > max_particles {
            self.pos.truncate(max_particles * 3);
            self.vel.truncate(max_particles * 3);
            self.temp_norm.truncate(max_particles);
            self.host_id.truncate(max_particles);
            self.ring_r.truncate(max_particles);
            self.ring_theta.truncate(max_particles);
            self.ring_z.truncate(max_particles);
            self.ring_omega.truncate(max_particles);
            self.ring_tilt.truncate(max_particles);
            self.render_f32.truncate(max_particles * PARTICLE_STRIDE);
        }
    }

    fn push_free_meta(&mut self) {
        self.host_id.push(0);
        self.ring_r.push(0.0);
        self.ring_theta.push(0.0);
        self.ring_z.push(0.0);
        self.ring_omega.push(0.0);
        self.ring_tilt.push(0.0);
    }

    /// Spawn unconditionally stable host-bound planetary ring particles with axial tilt
    /// and a realistic Cassini Division gap. Releases cleanly as free debris if host is destroyed.
    #[allow(clippy::too_many_arguments)]
    fn spawn_bound_ring(
        &mut self,
        host_id: u64,
        center_pos: Vec3,
        center_vel: Vec3,
        parent_mass: f64,
        inner_r: f64,
        outer_r: f64,
        tilt_rad: f64,
        count: usize,
        temp: f32,
        seed: u64,
    ) {
        if parent_mass <= 0.0 || inner_r <= 0.0 || outer_r <= inner_r {
            return;
        }
        let room = self.max_particles.saturating_sub(self.len());
        let to_spawn = count.min(room);
        let mut rng = Xorshift64::new(seed);
        let mu = G * parent_mass;
        let two_pi = 2.0 * std::f64::consts::PI;
        let (sin_tilt, cos_tilt) = tilt_rad.sin_cos();
        let cassini_lo = SATURN_RADIUS_AU * 1.95;
        let cassini_hi = SATURN_RADIUS_AU * 2.04;

        for _ in 0..to_spawn {
            let mut r = inner_r;
            for _ in 0..6 {
                let u = rng.next_f64();
                let candidate =
                    (inner_r * inner_r + u * (outer_r * outer_r - inner_r * inner_r)).sqrt();
                if candidate < cassini_lo || candidate > cassini_hi || rng.next_f64() < 0.1 {
                    r = candidate;
                    break;
                }
                r = candidate;
            }
            let theta = rng.next_f64() * two_pi;
            let (sin_t, cos_t) = theta.sin_cos();
            let z_jitter = (rng.next_f64() - 0.5) * inner_r * 0.008;
            let omega = (mu / (r * r * r)).sqrt();
            let v_circ = r * omega;

            let lx = r * cos_t;
            let ly = r * sin_t;
            let lz = z_jitter;
            let rx = lx;
            let ry = ly * cos_tilt - lz * sin_tilt;
            let rz = ly * sin_tilt + lz * cos_tilt;

            let lvx = -v_circ * sin_t;
            let lvy = v_circ * cos_t;

            self.pos.push(center_pos.x + rx);
            self.pos.push(center_pos.y + ry);
            self.pos.push(center_pos.z + rz);

            self.vel.push(center_vel.x + lvx);
            self.vel.push(center_vel.y + lvy * cos_tilt);
            self.vel.push(center_vel.z + lvy * sin_tilt);

            // Subtle icy radial albedo variation (B-ring brighter than C/A rings).
            let band_tint = if r < cassini_lo && r > SATURN_RADIUS_AU * 1.55 {
                0.08
            } else {
                0.22
            };
            self.temp_norm.push(
                (temp * 0.5 + band_tint * 0.5 + rng.next_f64() as f32 * 0.06).clamp(0.05, 0.35),
            );

            self.host_id.push(host_id);
            self.ring_r.push(r);
            self.ring_theta.push(theta);
            self.ring_z.push(z_jitter);
            self.ring_omega.push(omega);
            self.ring_tilt.push(tilt_rad);
        }
        self.render_f32.resize(self.len() * PARTICLE_STRIDE, 0.0);
    }

    fn spawn_debris_burst(
        &mut self,
        center_pos: Vec3,
        center_vel: Vec3,
        spread_speed: f64,
        count: usize,
        temp: f32,
        seed: u64,
    ) {
        let room = self.max_particles.saturating_sub(self.len());
        let to_spawn = count.min(room);
        let mut rng = Xorshift64::new(seed);
        let two_pi = 2.0 * std::f64::consts::PI;

        for _ in 0..to_spawn {
            let phi = rng.next_f64() * two_pi;
            let cos_theta = rng.next_f64() * 2.0 - 1.0;
            let sin_theta = (1.0 - cos_theta * cos_theta).max(0.0).sqrt();
            let (sin_p, cos_p) = phi.sin_cos();
            let speed = spread_speed * (0.25 + 0.75 * rng.next_f64());
            let dir = Vec3::new(sin_theta * cos_p, sin_theta * sin_p, cos_theta);

            let offset = dir * (km_to_au(2_000.0) * rng.next_f64());
            self.pos.push(center_pos.x + offset.x);
            self.pos.push(center_pos.y + offset.y);
            self.pos.push(center_pos.z + offset.z);

            self.vel.push(center_vel.x + dir.x * speed);
            self.vel.push(center_vel.y + dir.y * speed);
            self.vel.push(center_vel.z + dir.z * speed);

            self.temp_norm
                .push((temp * (0.7 + 0.3 * rng.next_f64() as f32)).clamp(0.0, 1.0));
            self.push_free_meta();
        }
        self.render_f32.resize(self.len() * PARTICLE_STRIDE, 0.0);
    }

    /// Spawn a tidally elongated debris stream around a disrupted satellite with differential
    /// Keplerian shear velocities so gravity naturally pulls it into an orbiting ring.
    #[allow(clippy::too_many_arguments)]
    fn spawn_tidal_stream(
        &mut self,
        primary_pos: Vec3,
        primary_vel: Vec3,
        primary_mass: f64,
        sat_pos: Vec3,
        sat_vel: Vec3,
        roche_radius_au: f64,
        count: usize,
        seed: u64,
    ) {
        if primary_mass <= 0.0 || roche_radius_au <= 0.0 {
            return;
        }
        let room = self.max_particles.saturating_sub(self.len());
        let to_spawn = count.min(room);
        if to_spawn == 0 {
            return;
        }

        let mut rng = Xorshift64::new(seed);
        let rel = sat_pos - primary_pos;
        let r_sat = rel.norm().max(roche_radius_au * 0.25);
        let radial = if rel.norm_sq() > 1e-24 {
            rel / rel.norm()
        } else {
            Vec3::new(1.0, 0.0, 0.0)
        };
        let mut tangent = Vec3::new(-radial.y, radial.x, 0.0);
        if tangent.norm_sq() < 1e-12 {
            tangent = Vec3::new(0.0, 1.0, 0.0);
        } else {
            tangent = tangent.normalize_or_zero();
        }
        // Keep prograde alignment consistent with satellite's orbital motion.
        let rel_vel = sat_vel - primary_vel;
        if tangent.dot(rel_vel) < 0.0 {
            tangent = -tangent;
        }

        let mu = G * primary_mass;
        let stream_half_radial = roche_radius_au * 0.28;
        let stream_half_tan = roche_radius_au * 0.55;
        let stream_z = roche_radius_au * 0.04;

        for _ in 0..to_spawn {
            let dr = (rng.next_f64() * 2.0 - 1.0) * stream_half_radial;
            let dt = (rng.next_f64() * 2.0 - 1.0) * stream_half_tan;
            let dz = (rng.next_f64() - 0.5) * stream_z;
            let p_pos = sat_pos + radial * dr + tangent * dt + Vec3::new(0.0, 0.0, dz);

            let p_rel = p_pos - primary_pos;
            let p_r = p_rel.norm().max(roche_radius_au * 0.2);
            let p_rad = p_rel / p_r;
            let p_tan = if rel_vel.dot(Vec3::new(-p_rad.y, p_rad.x, 0.0)) >= 0.0 {
                Vec3::new(-p_rad.y, p_rad.x, 0.0).normalize_or_zero()
            } else {
                Vec3::new(p_rad.y, -p_rad.x, 0.0).normalize_or_zero()
            };

            // Differential Keplerian shear blends circular velocity at particle radius with satellite velocity.
            let v_circ_p = (mu / p_r).sqrt();
            let v_circ_sat = (mu / r_sat).sqrt();
            let shear = v_circ_p - v_circ_sat;
            let jitter_speed = v_circ_sat * 0.045;
            let p_vel = sat_vel
                + p_tan * (shear + (rng.next_f64() - 0.5) * jitter_speed)
                + p_rad * ((rng.next_f64() - 0.5) * jitter_speed * 0.8);

            self.pos.push(p_pos.x);
            self.pos.push(p_pos.y);
            self.pos.push(p_pos.z);

            self.vel.push(p_vel.x);
            self.vel.push(p_vel.y);
            self.vel.push(p_vel.z);

            let temp = (0.35 + 0.37 * rng.next_f64() as f32).clamp(0.35, 0.72);
            self.temp_norm.push(temp);
            self.push_free_meta();
        }
        self.render_f32.resize(self.len() * PARTICLE_STRIDE, 0.0);
    }

    fn compute_accel(&mut self, bodies: &[Body]) {
        let count = self.len();
        self.acc_scratch.resize(count * 3, 0.0);
        for i in 0..count {
            if self.host_id[i] != 0 {
                continue;
            }
            let px = self.pos[i * 3];
            let py = self.pos[i * 3 + 1];
            let pz = self.pos[i * 3 + 2];
            let mut ax = 0.0;
            let mut ay = 0.0;
            let mut az = 0.0;

            for b in bodies {
                if b.mass <= 0.0 {
                    continue;
                }
                let dx = px - b.position.x;
                let dy = py - b.position.y;
                let dz = pz - b.position.z;
                // Gentle softening at 5% of body radius keeps close debris streams physical.
                let soft = 0.05 * b.radius.max(1e-8);
                let r2 = dx * dx + dy * dy + dz * dz + soft * soft;
                let inv_r3 = 1.0 / (r2 * r2.sqrt());
                let factor = -G * b.mass * inv_r3;
                ax += dx * factor;
                ay += dy * factor;
                az += dz * factor;
            }
            self.acc_scratch[i * 3] = ax;
            self.acc_scratch[i * 3 + 1] = ay;
            self.acc_scratch[i * 3 + 2] = az;
        }
    }

    fn step_verlet(&mut self, bodies: &[Body], dt_days: f64) {
        let count = self.len();
        if count == 0 || dt_days == 0.0 || bodies.is_empty() {
            return;
        }

        // 1. Advance unconditionally stable host-bound planetary rings analytically.
        let two_pi = 2.0 * std::f64::consts::PI;
        let mut has_free = false;
        for i in 0..count {
            let hid = self.host_id[i];
            if hid == 0 {
                has_free = true;
                continue;
            }
            if let Some(host) = bodies.iter().find(|b| b.id == hid) {
                let r = self.ring_r[i];
                let omega = self.ring_omega[i];
                let theta = (self.ring_theta[i] + omega * dt_days).rem_euclid(two_pi);
                self.ring_theta[i] = theta;
                let (sin_t, cos_t) = theta.sin_cos();
                let (sin_tilt, cos_tilt) = self.ring_tilt[i].sin_cos();
                let lx = r * cos_t;
                let ly = r * sin_t;
                let lz = self.ring_z[i];
                let v_circ = r * omega;
                let lvx = -v_circ * sin_t;
                let lvy = v_circ * cos_t;

                let b3 = i * 3;
                self.pos[b3] = host.position.x + lx;
                self.pos[b3 + 1] = host.position.y + (ly * cos_tilt - lz * sin_tilt);
                self.pos[b3 + 2] = host.position.z + (ly * sin_tilt + lz * cos_tilt);

                self.vel[b3] = host.velocity.x + lvx;
                self.vel[b3 + 1] = host.velocity.y + lvy * cos_tilt;
                self.vel[b3 + 2] = host.velocity.z + lvy * sin_tilt;
            } else {
                // Host destroyed or merged: release ring particle as free N-body debris.
                self.host_id[i] = 0;
                has_free = true;
            }
        }

        // 2. Symplectic kick-drift-kick Verlet with adaptive substepping for free debris.
        if has_free {
            let mut substeps = 2_usize;
            while (dt_days.abs() / substeps as f64) > 0.015 && substeps < 24 {
                substeps += 1;
            }
            let dt = dt_days / substeps as f64;
            let half_dt = 0.5 * dt;

            for _ in 0..substeps {
                self.compute_accel(bodies);
                for i in 0..count {
                    if self.host_id[i] != 0 {
                        continue;
                    }
                    let b3 = i * 3;
                    self.vel[b3] += self.acc_scratch[b3] * half_dt;
                    self.vel[b3 + 1] += self.acc_scratch[b3 + 1] * half_dt;
                    self.vel[b3 + 2] += self.acc_scratch[b3 + 2] * half_dt;
                    self.pos[b3] += self.vel[b3] * dt;
                    self.pos[b3 + 1] += self.vel[b3 + 1] * dt;
                    self.pos[b3 + 2] += self.vel[b3 + 2] * dt;
                }
                self.compute_accel(bodies);
                for i in 0..count {
                    if self.host_id[i] != 0 {
                        continue;
                    }
                    let b3 = i * 3;
                    self.vel[b3] += self.acc_scratch[b3] * half_dt;
                    self.vel[b3 + 1] += self.acc_scratch[b3 + 1] * half_dt;
                    self.vel[b3 + 2] += self.acc_scratch[b3 + 2] * half_dt;
                }
            }
        }

        // Smooth radiative cooling toward icy ambient temperature (0.16) for free debris only.
        let cool = (-dt_days.abs() * 0.035).exp() as f32;
        for (i, temp) in self.temp_norm.iter_mut().enumerate() {
            if self.host_id[i] == 0 && *temp > 0.16 {
                *temp = 0.16 + (*temp - 0.16) * cool;
            }
        }
    }

    fn sync_render_buffer(&mut self, origin: Vec3) {
        let count = self.len();
        self.render_f32.resize(count * PARTICLE_STRIDE, 0.0);
        for i in 0..count {
            let base_p = i * 3;
            let base_out = i * PARTICLE_STRIDE;
            self.render_f32[base_out] = (self.pos[base_p] - origin.x) as f32;
            self.render_f32[base_out + 1] = (self.pos[base_p + 1] - origin.y) as f32;
            self.render_f32[base_out + 2] = (self.pos[base_p + 2] - origin.z) as f32;
            self.render_f32[base_out + 3] = self.temp_norm[i];
        }
    }
}

/// WebAssembly simulation wrapper with zero-copy flat output buffers.
#[wasm_bindgen]
#[derive(Debug)]
pub struct WasmSimulation {
    sim: Simulation,
    particles: TestParticleCloud,
    gw_history: GwHistoryRing,
    gw_ringdown_amp: f64,
    gw_ringdown_time: f64,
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
    event_seed: u64,
}

#[wasm_bindgen]
impl WasmSimulation {
    #[wasm_bindgen(constructor)]
    pub fn new(scenario_code: u8) -> Self {
        let sim = Simulation::from_scenario(
            decode_scenario_kind(scenario_code),
            PhysicsConfig::default(),
        );
        let mut instance = Self {
            sim,
            particles: TestParticleCloud::new(MAX_DEFAULT_PARTICLES),
            gw_history: GwHistoryRing::new(GW_HISTORY_CAPACITY),
            gw_ringdown_amp: 0.0,
            gw_ringdown_time: 0.0,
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
            event_seed: 0xA5A5_5A5A_1234_5678,
        };
        instance.record_gw_sample();
        instance.spawn_scenario_decorations(decode_scenario_kind(scenario_code));
        instance.sync_render_buffers(0.0, 0.0, 0.0);
        instance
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

    pub fn load_scenario(&mut self, scenario_code: u8) {
        let kind = decode_scenario_kind(scenario_code);
        self.sim = Simulation::from_scenario(kind, self.sim.config().clone());
        self.events_f64.clear();
        self.particles.clear();
        self.gw_history.clear();
        self.gw_ringdown_amp = 0.0;
        self.gw_ringdown_time = 0.0;
        self.record_gw_sample();
        self.spawn_scenario_decorations(kind);
        self.sync_render_buffers(0.0, 0.0, 0.0);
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
                    SATURN_RADIUS_AU * 1.4,
                    SATURN_RADIUS_AU * 2.45,
                    SATURN_AXIAL_TILT_RAD,
                    1_200,
                    0.15,
                    0x5A70_9001,
                );
            }
        }
    }

    pub fn set_max_particles(&mut self, max_particles: usize) {
        self.particles.set_max_particles(max_particles);
    }

    pub fn step(&mut self, dt_days: f64) {
        self.sim.step(dt_days);
        self.particles.step_verlet(self.sim.bodies(), dt_days);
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
                    let spread_speed = (impact_energy.sqrt() * 0.25).clamp(0.004, 0.06);
                    let ejecta_count = (self.particles.max_particles / 10).clamp(180, 1_200);
                    self.particles.spawn_debris_burst(
                        position,
                        surv_vel,
                        spread_speed,
                        ejecta_count,
                        0.98,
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
                        let stream_count = (self.particles.max_particles / 4).clamp(450, 2_400);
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
            }
        }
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
        let id = self.sim.add_preset_body(
            decode_body_kind(kind_code),
            Vec3::new(x, y, z),
            Vec3::new(vx, vy, vz),
        );
        if decode_body_kind(kind_code) == BodyKind::Saturn {
            if let Some(sat) = self.sim.bodies().iter().find(|b| b.id == id) {
                self.event_seed = self.event_seed.wrapping_add(1337);
                self.particles.spawn_bound_ring(
                    sat.id,
                    sat.position,
                    sat.velocity,
                    sat.mass,
                    SATURN_RADIUS_AU * 1.4,
                    SATURN_RADIUS_AU * 2.45,
                    SATURN_AXIAL_TILT_RAD,
                    800,
                    0.15,
                    self.event_seed,
                );
            }
        }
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
        let (id, _) = self.sim.add_body_auto_orbit(
            decode_body_kind(kind_code),
            Vec3::new(x, y, z),
            retrograde,
            Vec3::UNIT_Z,
            balance_recoil,
        );
        if decode_body_kind(kind_code) == BodyKind::Saturn {
            if let Some(sat) = self.sim.bodies().iter().find(|b| b.id == id) {
                self.event_seed = self.event_seed.wrapping_add(1337);
                self.particles.spawn_bound_ring(
                    sat.id,
                    sat.position,
                    sat.velocity,
                    sat.mass,
                    SATURN_RADIUS_AU * 1.4,
                    SATURN_RADIUS_AU * 2.45,
                    SATURN_AXIAL_TILT_RAD,
                    800,
                    0.15,
                    self.event_seed,
                );
            }
        }
        u32::try_from(id).unwrap_or(u32::MAX)
    }

    pub fn remove_body(&mut self, id: u32) -> bool {
        self.sim.remove_body(u64::from(id))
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
        self.sim.reposition_body(
            u64::from(id),
            Vec3::new(x, y, z),
            auto_reorbit,
            retrograde,
            Vec3::UNIT_Z,
        )
    }

    pub fn set_relativity_mode(&mut self, mode_code: u8) {
        self.sim.config_mut().relativity_mode = decode_relativity_mode(mode_code);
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
    /// pre-allocated WASM buffers for zero-copy JavaScript/WebGPU reads.
    pub fn sync_render_buffers(&mut self, origin_x: f64, origin_y: f64, origin_z: f64) {
        let origin = Vec3::new(origin_x, origin_y, origin_z);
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
        center_x: f64,
        center_y: f64,
        center_z: f64,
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
        let x_start = center_x - half_extent_au;
        let y_start = center_y - half_extent_au;
        let t = self.sim.time_days();

        let (src_cx, src_cy) = self
            .gw_history
            .newest()
            .map_or((center_x, center_y), |s| (s.cx, s.cy));
        let span_days = self.gw_history.span_days();
        let c_scale_factor = self
            .sim
            .config()
            .speed_of_light_scale
            .clamp(0.02, 1.0)
            .sqrt();
        let v_wave = if self.gw_history.samples.len() >= 2 && span_days > 0.0 {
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

        // Log-compressed depth keeps Sun, Blue Giant, White Dwarf, and Earth wells all legible.
        let visual_scale = half_extent_au * 0.22;
        let ref_phi = G * 0.25 / (half_extent_au * 0.35).max(1e-9);
        let emit_ripples = gw_ripple_amp > 1e-5;

        for iy in 0..side {
            let wy = y_start + (iy as f64) * step;
            let ry = wy - src_cy;
            for ix in 0..side {
                let wx = x_start + (ix as f64) * step;
                let rx = wx - src_cx;
                let phi = gravitational_potential_at(bodies, Vec3::new(wx, wy, center_z), c);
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
        kind_code: u8,
        x: f64,
        y: f64,
        z: f64,
        retrograde: bool,
    ) -> bool {
        let probe = Body::from_preset(0, decode_body_kind(kind_code), Vec3::ZERO, Vec3::ZERO);
        if let Some(sol) = compute_auto_orbit_velocity(
            self.sim.bodies(),
            Vec3::new(x, y, z),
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
        let preview = self.sim.predict_placement(
            decode_body_kind(kind_code),
            Vec3::new(x, y, z),
            Vec3::new(vx, vy, vz),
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

        encode_orbit_classification(preview.classification)
    }

    pub fn clear_events(&mut self) {
        self.events_f64.clear();
    }

    // Zero-copy linear-memory buffer pointers and lengths.
    pub fn render_buffer_ptr(&self) -> usize {
        self.render_f32.as_ptr() as usize
    }

    pub fn render_buffer_len(&self) -> usize {
        self.render_f32.len()
    }

    pub fn body_ids_ptr(&self) -> usize {
        self.body_ids_u32.as_ptr() as usize
    }

    pub fn body_ids_len(&self) -> usize {
        self.body_ids_u32.len()
    }

    pub fn particles_buffer_ptr(&self) -> usize {
        self.particles.render_f32.as_ptr() as usize
    }

    pub fn particles_buffer_len(&self) -> usize {
        self.particles.render_f32.len()
    }

    pub fn spacetime_grid_ptr(&self) -> usize {
        self.spacetime_grid_f32.as_ptr() as usize
    }

    pub fn spacetime_grid_len(&self) -> usize {
        self.spacetime_grid_f32.len()
    }

    pub fn spacetime_ripple_ptr(&self) -> usize {
        self.spacetime_ripple_f32.as_ptr() as usize
    }

    pub fn spacetime_ripple_len(&self) -> usize {
        self.spacetime_ripple_f32.len()
    }

    pub fn diagnostics_ptr(&self) -> usize {
        self.diagnostics_f64.as_ptr() as usize
    }

    pub fn events_ptr(&self) -> usize {
        self.events_f64.as_ptr() as usize
    }

    pub fn events_len(&self) -> usize {
        self.events_f64.len()
    }

    pub fn auto_orbit_ptr(&self) -> usize {
        self.auto_orbit_f64.as_ptr() as usize
    }

    pub fn preview_comoving_ptr(&self) -> usize {
        self.preview_comoving_f32.as_ptr() as usize
    }

    pub fn preview_comoving_len(&self) -> usize {
        self.preview_comoving_f32.len()
    }

    pub fn preview_world_ptr(&self) -> usize {
        self.preview_world_f32.as_ptr() as usize
    }

    pub fn preview_world_len(&self) -> usize {
        self.preview_world_f32.len()
    }

    pub fn preview_elements_ptr(&self) -> usize {
        self.preview_elements_f64.as_ptr() as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solar_system_packs_floating_origin_buffers_and_rings() {
        let mut ws = WasmSimulation::new(1); // OurSolarSystem
        assert_eq!(ws.body_count(), 6);
        assert_eq!(ws.particle_count(), 1_200);
        assert_eq!(ws.render_buffer_len(), 6 * BODY_STRIDE);

        // Shift floating origin onto Earth and ensure Earth sits at (0, 0, 0) in f32 output.
        let earth_pos = ws.sim.bodies()[2].position;
        ws.sync_render_buffers(earth_pos.x, earth_pos.y, earth_pos.z);
        let base = 2 * BODY_STRIDE;
        assert!(ws.render_f32[base].abs() < 1e-6);
        assert!(ws.render_f32[base + 1].abs() < 1e-6);
        assert!(ws.render_f32[base + 2].abs() < 1e-6);

        ws.step(1.0);
        ws.update_spacetime_grid(0.0, 0.0, 0.0, 12.0, 16, 1.0);
        assert_eq!(ws.spacetime_grid_len(), 17 * 17);
        assert!(ws.spacetime_grid_f32.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn auto_orbit_and_prediction_buffers_populate() {
        let mut ws = WasmSimulation::new(0); // BlankCosmos
        let sun_id = ws.add_preset_body(1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        assert_eq!(sun_id, 1);

        let found = ws.compute_auto_orbit_into_scratch(5, 1.0, 0.0, 0.0, false);
        assert!(found);
        assert!((ws.auto_orbit_f64[0] - 1.0).abs() < 1e-12);
        let vy = ws.auto_orbit_f64[2];
        assert!(vy > 0.01);

        let class_code = ws.predict_placement(5, 1.0, 0.0, 0.0, 0.0, vy, 0.0, 48, true);
        assert_eq!(class_code, 0); // StableCircular
        assert_eq!(ws.preview_comoving_len(), 48 * 3);
        assert_eq!(ws.preview_world_len(), 48 * 3);
        assert!(ws.preview_elements_f64[2] < 1e-3);
    }

    #[test]
    fn roche_scenario_disrupts_and_spawns_debris() {
        let mut ws = WasmSimulation::new(6); // RocheTidalShredding
        ws.set_collisions_enabled(false);
        for _ in 0..40 {
            ws.step(0.005);
            if ws.events_len() > 0 {
                break;
            }
        }
        assert!(ws.events_len() >= EVENT_STRIDE);
        assert!(ws.particle_count() > 0);
    }

    #[test]
    fn gw_retarded_ripples_populate_for_binary_pulsar_and_silence_in_newtonian() {
        let mut ws = WasmSimulation::new(3); // BinaryPulsarInspiral
        ws.set_speed_of_light_scale(0.1);
        for _ in 0..24 {
            ws.step(0.0005);
        }
        ws.update_spacetime_grid(0.0, 0.0, 0.0, 0.006, 20, 1.5);
        assert_eq!(ws.spacetime_ripple_len(), 21 * 21);
        assert!(ws.spacetime_ripple_f32.iter().all(|v| v.is_finite()));
        let max_pn = ws
            .spacetime_ripple_f32
            .iter()
            .fold(0.0_f32, |acc, v| acc.max(v.abs()));
        assert!(
            max_pn > 1e-4,
            "expected active GW ripple amplitude, got {max_pn}"
        );

        // Switching to Newtonian mode silences new GW emissions.
        ws.set_relativity_mode(0); // NewtonianOnly
        ws.load_scenario(3);
        for _ in 0..10 {
            ws.step(0.0005);
        }
        ws.update_spacetime_grid(0.0, 0.0, 0.0, 0.006, 16, 1.5);
        let max_newt = ws
            .spacetime_ripple_f32
            .iter()
            .fold(0.0_f32, |acc, v| acc.max(v.abs()));
        assert!(
            max_newt < 1e-9,
            "expected silent Newtonian grid, got {max_newt}"
        );
    }

    #[test]
    fn roche_tidal_stream_and_merger_ejecta_cool_smoothly() {
        let mut ws = WasmSimulation::new(0); // BlankCosmos
        ws.add_preset_body(1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0); // Sun
        ws.add_preset_body(5, 0.004, 0.0, 0.0, -0.1, 0.0, 0.0); // Plunging Earth
        let mut saw_merger = false;
        for _ in 0..40 {
            ws.step(0.005);
            if ws.events_len() >= EVENT_STRIDE {
                saw_merger = true;
                break;
            }
        }
        assert!(saw_merger);
        assert!(ws.gw_ringdown_amp > 0.0);
        let initial_hot = ws
            .particles
            .temp_norm
            .iter()
            .copied()
            .fold(0.0_f32, f32::max);
        assert!(initial_hot > 0.5);

        ws.step(20.0);
        let cooled_max = ws
            .particles
            .temp_norm
            .iter()
            .copied()
            .fold(0.0_f32, f32::max);
        assert!(
            cooled_max < initial_hot,
            "expected ejecta cooling: {cooled_max} < {initial_hot}"
        );
    }

    #[test]
    fn reposition_body_moves_and_reorbits_cleanly() {
        let mut ws = WasmSimulation::new(0); // BlankCosmos
        ws.add_preset_body(1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0); // Sun (id 1)
        let earth_id = ws.add_body_auto_orbit(5, 1.0, 0.0, 0.0, false, false); // Earth (id 2)

        assert!(ws.reposition_body(earth_id, 2.0, 0.0, 0.0, true, false));
        ws.sync_render_buffers(0.0, 0.0, 0.0);

        let base = BODY_STRIDE; // Earth is index 1
        assert!((ws.render_f32[base] - 2.0).abs() < 1e-5);
        assert!(ws.render_f32[base + 1].abs() < 1e-5);

        let vy = f64::from(ws.render_f32[base + 5]);
        let expected_v = (G / 2.0).sqrt();
        assert!(
            (vy - expected_v).abs() / expected_v < 1e-3,
            "expected circular speed {expected_v}, got {vy}"
        );
        assert!(ws.render_f32.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn saturn_rings_remain_bound_at_high_time_warp() {
        let mut ws = WasmSimulation::new(1); // OurSolarSystem
        assert_eq!(ws.particle_count(), 1_200);
        for _ in 0..60 {
            ws.step(6.0); // 360 days total at 1 yr/s warp steps
        }
        let saturn = ws
            .sim
            .bodies()
            .iter()
            .find(|b| b.kind == BodyKind::Saturn)
            .expect("Saturn must exist in OurSolarSystem");
        let min_r = SATURN_RADIUS_AU * 1.35;
        let max_r = SATURN_RADIUS_AU * 2.55;
        for i in 0..ws.particles.len() {
            let b3 = i * 3;
            let p = Vec3::new(
                ws.particles.pos[b3],
                ws.particles.pos[b3 + 1],
                ws.particles.pos[b3 + 2],
            );
            let dist = p.distance(saturn.position);
            assert!(
                (min_r..=max_r).contains(&dist),
                "Saturn ring particle {i} escaped to {dist} AU (expected [{min_r}, {max_r}])"
            );
        }
    }
}
