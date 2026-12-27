//! Massless test-particle cloud supporting unconditionally stable host-bound planetary rings
//! and symplectic kick-drift-kick Verlet free debris (Roche streams & merger ejecta).
#![allow(clippy::cast_possible_truncation)]

use gravitation_core::units::{km_to_au, G, SATURN_RADIUS_AU, URANUS_RADIUS_AU};
use gravitation_core::{Body, Vec3};

/// Number of `f32` values packed per massless ring/debris particle in `render_f32`.
/// Layout: `rel_x, rel_y, rel_z, temp_norm` (`0` = cold ice, `1` = glowing ejecta).
pub const PARTICLE_STRIDE: usize = 4;

/// Default maximum particle budget shared between Web WASM and native engines.
pub const MAX_DEFAULT_PARTICLES: usize = 8_000;

/// Saturn's axial tilt in radians (26.73 degrees).
pub const SATURN_AXIAL_TILT_RAD: f64 = 0.466_527;

/// Uranus's axial tilt in radians (97.77 degrees — vertical pole-to-pole rings).
pub const URANUS_AXIAL_TILT_RAD: f64 = 1.706_408;

/// Deterministic xorshift64 PRNG so particle rings & ejecta need zero external crates.
#[derive(Debug, Clone)]
pub struct Xorshift64 {
    state: u64,
}

impl Xorshift64 {
    pub fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    /// Uniform float in `[0, 1)`.
    pub fn next_f64(&mut self) -> f64 {
        let shifted = self.next_u64() >> 11;
        (shifted as f64) * (1.0 / ((1_u64 << 53) as f64))
    }
}

/// Fast massless test-particle cloud supporting both:
/// 1) Unconditionally stable host-bound planetary rings (Saturn's rings with Cassini gap & 26.7° tilt)
/// 2) Symplectic kick-drift-kick Verlet free particles (Roche streams & merger ejecta).
#[derive(Debug)]
pub struct TestParticleCloud {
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
    pub fn new(max_particles: usize) -> Self {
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

    pub fn len(&self) -> usize {
        self.temp_norm.len()
    }

    pub fn is_empty(&self) -> bool {
        self.temp_norm.is_empty()
    }

    pub fn max_particles(&self) -> usize {
        self.max_particles
    }

    pub fn positions(&self) -> &[f64] {
        &self.pos
    }

    pub fn velocities(&self) -> &[f64] {
        &self.vel
    }

    pub fn temp_norm(&self) -> &[f32] {
        &self.temp_norm
    }

    pub fn host_ids(&self) -> &[u64] {
        &self.host_id
    }

    pub fn render_f32(&self) -> &[f32] {
        &self.render_f32
    }

    pub fn clear(&mut self) {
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

    pub fn set_max_particles(&mut self, max_particles: usize) {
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
    pub fn spawn_bound_ring(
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
        let cassini_lo = SATURN_RADIUS_AU * 1.94;
        let cassini_hi = SATURN_RADIUS_AU * 2.06;
        let encke_lo = SATURN_RADIUS_AU * 2.22;
        let encke_hi = SATURN_RADIUS_AU * 2.26;
        let _ = (inner_r, outer_r, temp);

        for _ in 0..to_spawn {
            let mut r = inner_r;
            let mut band_tint = 0.16_f32;
            // Realistic Saturn radial distribution with completely empty Cassini Division & Encke Gap.
            for _ in 0..16 {
                let pick = rng.next_f64();
                let (lo, hi, tint) = if pick < 0.10 {
                    // C Ring (faint crepe ring)
                    (SATURN_RADIUS_AU * 1.24, SATURN_RADIUS_AU * 1.52, 0.05)
                } else if pick < 0.62 {
                    // B Ring (brightest, densest icy ring)
                    (SATURN_RADIUS_AU * 1.53, cassini_lo, 0.18)
                } else if pick < 0.87 {
                    // A Ring inner (beyond empty Cassini Division)
                    (cassini_hi, encke_lo, 0.12)
                } else {
                    // A Ring outer + F Ring (beyond empty Encke Gap)
                    (encke_hi, SATURN_RADIUS_AU * 2.35, 0.10)
                };
                let u = rng.next_f64();
                let candidate = (lo * lo + u * (hi * hi - lo * lo)).sqrt();
                if (candidate < cassini_lo || candidate > cassini_hi)
                    && (candidate < encke_lo || candidate > encke_hi)
                {
                    r = candidate;
                    band_tint = tint;
                    break;
                }
            }
            let theta = rng.next_f64() * two_pi;
            let (sin_t, cos_t) = theta.sin_cos();
            let z_jitter = (rng.next_f64() - 0.5) * SATURN_RADIUS_AU * 0.004;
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

            self.temp_norm
                .push((band_tint + rng.next_f64() as f32 * 0.04).clamp(0.04, 0.24));

            self.host_id.push(host_id);
            self.ring_r.push(r);
            self.ring_theta.push(theta);
            self.ring_z.push(z_jitter);
            self.ring_omega.push(omega);
            self.ring_tilt.push(tilt_rad);
        }
        self.render_f32.resize(self.len() * PARTICLE_STRIDE, 0.0);
    }

    /// Spawn Uranus's narrow, faint, pole-to-pole vertical ice rings tilted at 97.77 deg.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_uranus_rings(
        &mut self,
        host_id: u64,
        center_pos: Vec3,
        center_vel: Vec3,
        parent_mass: f64,
        tilt_rad: f64,
        count: usize,
        seed: u64,
    ) {
        if parent_mass <= 0.0 {
            return;
        }
        let room = self.max_particles.saturating_sub(self.len());
        let to_spawn = count.min(room);
        let mut rng = Xorshift64::new(seed);
        let mu = G * parent_mass;
        let two_pi = 2.0 * std::f64::consts::PI;
        let (sin_tilt, cos_tilt) = tilt_rad.sin_cos();

        for _ in 0..to_spawn {
            let (lo, hi) = if rng.next_f64() < 0.42 {
                (URANUS_RADIUS_AU * 1.62, URANUS_RADIUS_AU * 1.78)
            } else {
                (URANUS_RADIUS_AU * 1.90, URANUS_RADIUS_AU * 2.02)
            };
            let u = rng.next_f64();
            let r = (lo * lo + u * (hi * hi - lo * lo)).sqrt();
            let theta = rng.next_f64() * two_pi;
            let (sin_t, cos_t) = theta.sin_cos();
            let z_jitter = (rng.next_f64() - 0.5) * URANUS_RADIUS_AU * 0.003;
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

            // Ultra-cool marker (0.03..0.07) tints Uranus rings pale cyan-silver in shader.
            self.temp_norm
                .push((0.03 + rng.next_f64() as f32 * 0.04).clamp(0.02, 0.07));

            self.host_id.push(host_id);
            self.ring_r.push(r);
            self.ring_theta.push(theta);
            self.ring_z.push(z_jitter);
            self.ring_omega.push(omega);
            self.ring_tilt.push(tilt_rad);
        }
        self.render_f32.resize(self.len() * PARTICLE_STRIDE, 0.0);
    }

    pub fn spawn_debris_burst(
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
    pub fn spawn_tidal_stream(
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

    /// Spawn a spiral galaxy disk around a supermassive core with logarithmic spiral arms.
    /// Stars use `temp_norm` in `[0.04, 0.96]` so the shader tints arms blue-white and cores golden-amber.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_spiral_galaxy(
        &mut self,
        center_pos: Vec3,
        center_vel: Vec3,
        core_mass: f64,
        disk_radius_au: f64,
        tilt_x_rad: f64,
        tilt_y_rad: f64,
        count: usize,
        warm_bias: f32,
        seed: u64,
    ) {
        if core_mass <= 0.0 || disk_radius_au <= 0.0 {
            return;
        }
        let room = self.max_particles.saturating_sub(self.len());
        let to_spawn = count.min(room);
        if to_spawn == 0 {
            return;
        }
        let mut rng = Xorshift64::new(seed);
        let mu = G * core_mass;
        let two_pi = 2.0 * std::f64::consts::PI;
        let (sx, cx) = tilt_x_rad.sin_cos();
        let (sy, cy) = tilt_y_rad.sin_cos();

        for i in 0..to_spawn {
            // Two dominant spiral arms with radial exponential profile.
            let u = rng.next_f64();
            let r_norm = u.powf(0.68);
            let r = disk_radius_au * (0.07 + 0.93 * r_norm);
            let arm = if (i & 1) == 0 {
                0.0
            } else {
                std::f64::consts::PI
            };
            let swirl = r_norm * 4.4;
            let scatter = (rng.next_f64() - 0.5) * (0.45 + 0.55 * r_norm);
            let theta = (arm + swirl + scatter).rem_euclid(two_pi);
            let z_local = (rng.next_f64() - 0.5) * disk_radius_au * (0.04 + 0.08 * (1.0 - r_norm));

            let (sin_t, cos_t) = theta.sin_cos();
            let lx = r * cos_t;
            let ly = r * sin_t;

            // Rotate by tilt_x then tilt_y for dramatic 3D collision plane.
            let ry1 = ly * cx - z_local * sx;
            let rz1 = ly * sx + z_local * cx;
            let rx = lx * cy + rz1 * sy;
            let rz = -lx * sy + rz1 * cy;

            // Slightly softened circular speed keeps arms cohesive while allowing tidal tails.
            let soft_r = (r * r + (disk_radius_au * 0.08).powi(2)).sqrt();
            let v_circ = (mu / soft_r).sqrt();
            let lvx = -v_circ * sin_t;
            let lvy = v_circ * cos_t;
            let rvy1 = lvy * cx;
            let rvz1 = lvy * sx;
            let rvx = lvx * cy + rvz1 * sy;
            let rvz = -lvx * sy + rvz1 * cy;

            self.pos.push(center_pos.x + rx);
            self.pos.push(center_pos.y + ry1);
            self.pos.push(center_pos.z + rz);

            self.vel.push(center_vel.x + rvx);
            self.vel.push(center_vel.y + rvy1);
            self.vel.push(center_vel.z + rvz);

            // Golden-amber core (~0.55..0.85) transitioning to blue-white O/B spiral arms (~0.04..0.14)
            let temp = if r_norm < 0.25 {
                (0.55 + warm_bias * 0.22 + rng.next_f64() as f32 * 0.14).clamp(0.45, 0.92)
            } else {
                (0.04 + r_norm as f32 * 0.08 + warm_bias * 0.18 + rng.next_f64() as f32 * 0.05)
                    .clamp(0.03, 0.42)
            };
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

    pub fn step_verlet(&mut self, bodies: &[Body], dt_days: f64) {
        let count = self.len();
        if count == 0 || dt_days == 0.0 || bodies.is_empty() {
            return;
        }

        // 1. Advance unconditionally stable host-bound planetary rings analytically.
        let two_pi = 2.0 * std::f64::consts::PI;
        let mut has_free = false;
        let mut cached_hid: u64 = 0;
        let mut cached_pos = Vec3::ZERO;
        let mut cached_vel = Vec3::ZERO;
        let mut cached_found = false;
        let mut any_host_lost = false;
        for i in 0..count {
            let hid = self.host_id[i];
            if hid == 0 {
                has_free = true;
                continue;
            }
            if hid != cached_hid {
                cached_hid = hid;
                if let Some(host) = bodies.iter().find(|b| b.id == hid) {
                    cached_pos = host.position;
                    cached_vel = host.velocity;
                    cached_found = true;
                } else {
                    cached_found = false;
                }
            }
            if cached_found {
                let r = self.ring_r[i];
                let omega = self.ring_omega[i];
                // Keep exact physical Keplerian omega for velocities, but gently clamp per-step
                // visual angular advance so rings never strobe/spin wildly at high time warp.
                let raw_dtheta = omega * dt_days;
                let dtheta = raw_dtheta / (1.0 + raw_dtheta.abs() / 0.016);
                let theta = (self.ring_theta[i] + dtheta).rem_euclid(two_pi);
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
                self.pos[b3] = cached_pos.x + lx;
                self.pos[b3 + 1] = cached_pos.y + (ly * cos_tilt - lz * sin_tilt);
                self.pos[b3 + 2] = cached_pos.z + (ly * sin_tilt + lz * cos_tilt);

                self.vel[b3] = cached_vel.x + lvx;
                self.vel[b3 + 1] = cached_vel.y + lvy * cos_tilt;
                self.vel[b3 + 2] = cached_vel.z + lvy * sin_tilt;
            } else {
                // Host destroyed or merged: prune ring particles instead of flooding free Verlet debris.
                self.host_id[i] = u64::MAX;
                any_host_lost = true;
            }
        }

        if any_host_lost {
            let mut write = 0_usize;
            for read in 0..self.temp_norm.len() {
                if self.host_id[read] == u64::MAX {
                    continue;
                }
                if write != read {
                    let r3 = read * 3;
                    let w3 = write * 3;
                    self.pos[w3] = self.pos[r3];
                    self.pos[w3 + 1] = self.pos[r3 + 1];
                    self.pos[w3 + 2] = self.pos[r3 + 2];
                    self.vel[w3] = self.vel[r3];
                    self.vel[w3 + 1] = self.vel[r3 + 1];
                    self.vel[w3 + 2] = self.vel[r3 + 2];
                    self.temp_norm[write] = self.temp_norm[read];
                    self.host_id[write] = self.host_id[read];
                    self.ring_r[write] = self.ring_r[read];
                    self.ring_theta[write] = self.ring_theta[read];
                    self.ring_z[write] = self.ring_z[read];
                    self.ring_omega[write] = self.ring_omega[read];
                    self.ring_tilt[write] = self.ring_tilt[read];
                }
                write += 1;
            }
            self.pos.truncate(write * 3);
            self.vel.truncate(write * 3);
            self.temp_norm.truncate(write);
            self.host_id.truncate(write);
            self.ring_r.truncate(write);
            self.ring_theta.truncate(write);
            self.ring_z.truncate(write);
            self.ring_omega.truncate(write);
            self.ring_tilt.truncate(write);
            self.render_f32.truncate(write * PARTICLE_STRIDE);
        }

        let count = self.len();
        if count == 0 {
            return;
        }

        // 2. Symplectic kick-drift-kick Verlet with bounded substepping (<= 4) for free debris.
        if has_free {
            let mut substeps = 2_usize;
            while (dt_days.abs() / substeps as f64) > 0.125 && substeps < 4 {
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
        // Skip cooling for galaxy-star clouds (> 1200 free particles without host binding).
        let free_count = self.host_id.iter().filter(|id| **id == 0).count();
        if free_count <= 2_500 {
            let cool = (-dt_days.abs() * 0.035).exp() as f32;
            for (i, temp) in self.temp_norm.iter_mut().enumerate() {
                if self.host_id[i] == 0 && *temp > 0.16 {
                    *temp = 0.16 + (*temp - 0.16) * cool;
                }
            }
        }
    }

    pub fn sync_render_buffer(&mut self, origin: Vec3) {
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
