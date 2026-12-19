//! First-person spaceship flight state, strict collision-prevention shields,
//! proximity radar contacts, and local Schwarzschild gravitational time dilation.

use gravitation_core::units::{au_to_km, C_AU_PER_DAY, G};
use gravitation_core::Vec3;

/// Default spaceship cruise speed in AU/s.
pub const DEFAULT_CRUISE_SPEED_AU_PER_SEC: f64 = 0.5;
/// Minimum spaceship cruise speed in AU/s.
pub const MIN_CRUISE_SPEED_AU_PER_SEC: f64 = 1e-4;
/// Maximum spaceship cruise speed in AU/s.
pub const MAX_CRUISE_SPEED_AU_PER_SEC: f64 = 5.0;
/// Lower camera pitch clamp (radians).
pub const MIN_PITCH_RAD: f64 = -1.48;
/// Upper camera pitch clamp (radians).
pub const MAX_PITCH_RAD: f64 = 1.48;
/// Default auto-zoom standoff distance in kilometers.
pub const AUTO_ZOOM_STANDOFF_KM: f64 = 1_000_000.0;

const MAX_RADAR_CONTACTS: usize = 12;

/// Obstacle shell used by the spaceship collision-prevention solver and radar.
#[derive(Debug, Clone)]
pub struct SpaceshipObstacle {
    pub id: u64,
    pub name: String,
    pub short_name: String,
    pub accent_rgb: [f32; 3],
    pub mass_solar: f64,
    pub position: Vec3,
    pub safe_radius_au: f64,
}

/// Output of the pure spaceship collision-prevention solver.
#[derive(Debug, Clone)]
pub struct SpaceshipCollisionResult {
    pub position: Vec3,
    pub velocity: Vec3,
    pub collision_shield_active: bool,
    pub shielded_body_name: Option<String>,
    pub nearest_body_name: Option<String>,
    pub nearest_distance_au: Option<f64>,
}

/// Per-frame directional thrust input normalized roughly to `[-1, 1]`.
#[derive(Debug, Default, Copy, Clone)]
pub struct SpaceshipInput {
    pub forward: f64,
    pub strafe: f64,
    pub vertical: f64,
    pub boost: bool,
}

/// One sorted horizontal proximity radar contact for the cockpit MFD.
#[derive(Debug, Clone)]
pub struct SpaceshipRadarContact {
    pub id: u64,
    pub short_name: String,
    pub accent_rgb: [f32; 3],
    pub rel_right: f64,
    pub rel_forward: f64,
    pub dist_au: f64,
}

/// Live telemetry snapshot emitted by `SpaceshipState::step`.
#[derive(Debug, Clone)]
pub struct SpaceshipTelemetry {
    pub active: bool,
    pub speed_km_s: f64,
    pub speed_au_per_sec: f64,
    pub cruise_speed_au_per_sec: f64,
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub local_time_dilation: f64,
    pub nearest_body_name: Option<String>,
    pub nearest_distance_km: Option<f64>,
    pub collision_shield_active: bool,
    pub shielded_body_name: Option<String>,
    pub radar_contacts: Vec<SpaceshipRadarContact>,
}

/// Pure collision-prevention solver that keeps the spaceship strictly outside every celestial
/// body's safety shell while preserving smooth tangential glide around objects.
pub fn resolve_spaceship_collision(
    position: Vec3,
    velocity: Vec3,
    obstacles: &[SpaceshipObstacle],
) -> SpaceshipCollisionResult {
    let mut pos = position;
    let mut vel = velocity;

    let mut collision_shield_active = false;
    let mut shielded_body_name: Option<String> = None;
    let mut nearest_body_name: Option<String> = None;
    let mut nearest_distance_au: Option<f64> = None;

    for obs in obstacles {
        let delta = pos - obs.position;
        let mut dist = delta.norm();

        if nearest_distance_au.is_none_or(|nearest| dist < nearest) {
            nearest_distance_au = Some(dist);
            nearest_body_name = Some(obs.name.clone());
        }

        if dist < obs.safe_radius_au {
            let normal = if dist < 1e-12 {
                dist = 1.0;
                Vec3::new(0.0, -1.0, 0.0)
            } else {
                delta / dist
            };

            // Push ship cleanly onto the safety shell surface.
            pos = obs.position + normal * obs.safe_radius_au;

            // Strip inward radial velocity so the ship glides tangentially without penetrating.
            let v_dot_n = vel.dot(normal);
            if v_dot_n < 0.0 {
                vel -= normal * v_dot_n;
            }

            collision_shield_active = true;
            shielded_body_name = Some(obs.name.clone());
            nearest_distance_au = Some(obs.safe_radius_au);
            nearest_body_name = Some(obs.name.clone());
        }
    }

    SpaceshipCollisionResult {
        position: pos,
        velocity: vel,
        collision_shield_active,
        shielded_body_name,
        nearest_body_name,
        nearest_distance_au,
    }
}

/// First-person spaceship flight state shared by native desktop, tablet, and future clients.
#[derive(Debug, Clone)]
pub struct SpaceshipState {
    position: Vec3,
    velocity: Vec3,
    yaw_rad: f64,
    pitch_rad: f64,
    cruise_speed_au_per_sec: f64,
    active: bool,
    invert_controls: bool,
}

impl Default for SpaceshipState {
    fn default() -> Self {
        Self::new()
    }
}

impl SpaceshipState {
    pub fn new() -> Self {
        Self {
            position: Vec3::new(0.0, -12.0, 6.0),
            velocity: Vec3::ZERO,
            yaw_rad: 0.0,
            pitch_rad: -0.35,
            cruise_speed_au_per_sec: DEFAULT_CRUISE_SPEED_AU_PER_SEC,
            active: false,
            invert_controls: false,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn position(&self) -> Vec3 {
        self.position
    }

    pub fn velocity(&self) -> Vec3 {
        self.velocity
    }

    pub fn yaw_rad(&self) -> f64 {
        self.yaw_rad
    }

    pub fn pitch_rad(&self) -> f64 {
        self.pitch_rad
    }

    pub fn forward_dir(&self) -> Vec3 {
        let (sin_p, cos_p) = self.pitch_rad.sin_cos();
        let (sin_y, cos_y) = self.yaw_rad.sin_cos();
        Vec3::new(cos_p * sin_y, cos_p * cos_y, sin_p)
    }

    pub fn right_dir(&self) -> Vec3 {
        let (sin_y, cos_y) = self.yaw_rad.sin_cos();
        Vec3::new(cos_y, -sin_y, 0.0)
    }

    pub fn cruise_speed_au_per_sec(&self) -> f64 {
        self.cruise_speed_au_per_sec
    }

    pub fn set_cruise_speed_au_per_sec(&mut self, speed: f64) {
        if speed.is_finite() {
            self.cruise_speed_au_per_sec =
                speed.clamp(MIN_CRUISE_SPEED_AU_PER_SEC, MAX_CRUISE_SPEED_AU_PER_SEC);
        }
    }

    pub fn adjust_cruise_speed_scroll(&mut self, delta_y: f64) {
        if delta_y == 0.0 || !delta_y.is_finite() {
            return;
        }
        let sign: f64 = if delta_y > 0.0 { 1.0 } else { -1.0 };
        let factor = (-sign * 0.16).exp();
        self.set_cruise_speed_au_per_sec(self.cruise_speed_au_per_sec * factor);
    }

    pub fn is_invert_controls(&self) -> bool {
        self.invert_controls
    }

    pub fn set_invert_controls(&mut self, invert: bool) {
        self.invert_controls = invert;
    }

    pub fn apply_look_delta(&mut self, dx_px: f64, dy_px: f64) {
        if !self.active {
            return;
        }
        self.yaw_rad += dx_px * 0.0045;
        let pitch_sign = if self.invert_controls { 1.0 } else { -1.0 };
        self.pitch_rad =
            (self.pitch_rad + pitch_sign * dy_px * 0.0045).clamp(MIN_PITCH_RAD, MAX_PITCH_RAD);
    }

    pub fn brake(&mut self) {
        self.velocity = Vec3::ZERO;
    }

    pub fn enter_from_orbit_camera(
        &mut self,
        focus_origin: Vec3,
        distance_au: f64,
        yaw_rad: f64,
        pitch_rad: f64,
    ) {
        let (sin_p, cos_p) = pitch_rad.sin_cos();
        let (sin_y, cos_y) = yaw_rad.sin_cos();
        self.position = Vec3::new(
            focus_origin.x + distance_au * cos_p * sin_y,
            focus_origin.y - distance_au * cos_p * cos_y,
            focus_origin.z + distance_au * sin_p,
        );
        self.velocity = Vec3::ZERO;
        self.face_point(focus_origin);
        self.active = true;
    }

    pub fn exit(&mut self) {
        self.active = false;
        self.velocity = Vec3::ZERO;
    }

    pub fn face_point(&mut self, target: Vec3) {
        let delta = target - self.position;
        let horiz = delta.x.hypot(delta.y);
        if horiz < 1e-12 && delta.z.abs() < 1e-12 {
            return;
        }
        self.yaw_rad = delta.x.atan2(delta.y);
        self.pitch_rad = delta.z.atan2(horiz).clamp(MIN_PITCH_RAD, MAX_PITCH_RAD);
    }

    pub fn warp_near_target(&mut self, target_pos: Vec3, standoff_au: f64) {
        let delta = self.position - target_pos;
        let len = delta.norm();
        let dir = if len > 1e-9 {
            delta / len
        } else {
            Vec3::new(0.0, -1.0, 0.25).normalize_or_zero()
        };
        self.position = target_pos + dir * standoff_au;
        self.velocity = Vec3::ZERO;
        self.face_point(target_pos);
    }

    pub fn step(
        &mut self,
        dt_sec: f64,
        input: SpaceshipInput,
        obstacles: &[SpaceshipObstacle],
    ) -> SpaceshipTelemetry {
        let yaw_deg = self.yaw_rad.to_degrees().rem_euclid(360.0);
        let pitch_deg = self.pitch_rad.to_degrees();

        if !self.active {
            return SpaceshipTelemetry {
                active: false,
                speed_km_s: 0.0,
                speed_au_per_sec: 0.0,
                cruise_speed_au_per_sec: self.cruise_speed_au_per_sec,
                yaw_deg,
                pitch_deg,
                local_time_dilation: 1.0,
                nearest_body_name: None,
                nearest_distance_km: None,
                collision_shield_active: false,
                shielded_body_name: None,
                radar_contacts: Vec::new(),
            };
        }

        let boost = if input.boost { 4.0 } else { 1.0 };
        let target_speed = self.cruise_speed_au_per_sec * boost;

        let fwd = self.forward_dir();
        let right = self.right_dir();
        let desired_vel = Vec3::new(
            (fwd.x * input.forward + right.x * input.strafe) * target_speed,
            (fwd.y * input.forward + right.y * input.strafe) * target_speed,
            (fwd.z * input.forward + input.vertical) * target_speed,
        );

        let blend = (dt_sec * 5.0).clamp(0.0, 1.0);
        let next_vel = self.velocity + (desired_vel - self.velocity) * blend;
        let next_pos = self.position + next_vel * dt_sec;

        let resolved = resolve_spaceship_collision(next_pos, next_vel, obstacles);
        self.position = resolved.position;
        self.velocity = resolved.velocity;

        let speed_au_s = self.velocity.norm();
        let c2 = C_AU_PER_DAY * C_AU_PER_DAY;
        let (sin_y, cos_y) = self.yaw_rad.sin_cos();
        let mut grav_pot_sum = 0.0;
        let mut radar_contacts = Vec::with_capacity(obstacles.len());

        for obs in obstacles {
            let rel = obs.position - self.position;
            let dist_au = rel.norm();
            if obs.mass_solar > 0.0 && dist_au > 1e-9 {
                grav_pot_sum += (2.0 * G * obs.mass_solar) / (c2 * dist_au);
            }
            radar_contacts.push(SpaceshipRadarContact {
                id: obs.id,
                short_name: obs.short_name.clone(),
                accent_rgb: obs.accent_rgb,
                rel_right: rel.x * cos_y - rel.y * sin_y,
                rel_forward: rel.x * sin_y + rel.y * cos_y,
                dist_au,
            });
        }
        radar_contacts.sort_by(|a, b| a.dist_au.total_cmp(&b.dist_au));
        radar_contacts.truncate(MAX_RADAR_CONTACTS);

        let local_time_dilation = (1.0 - grav_pot_sum).max(0.01).sqrt();

        SpaceshipTelemetry {
            active: true,
            speed_km_s: au_to_km(speed_au_s),
            speed_au_per_sec: speed_au_s,
            cruise_speed_au_per_sec: self.cruise_speed_au_per_sec,
            yaw_deg,
            pitch_deg,
            local_time_dilation,
            nearest_body_name: resolved.nearest_body_name,
            nearest_distance_km: resolved.nearest_distance_au.map(au_to_km),
            collision_shield_active: resolved.collision_shield_active,
            shielded_body_name: resolved.shielded_body_name,
            radar_contacts,
        }
    }
}
