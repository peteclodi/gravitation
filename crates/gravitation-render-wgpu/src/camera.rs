//! Floating-origin orbit and first-person spaceship camera math.
#![allow(clippy::cast_possible_truncation)]

use glam::{Mat4, Vec3 as GlVec3, Vec4};
use gravitation_sim::gravitation_core::Vec3 as SimVec3;
use gravitation_sim::SpaceshipState;

const MIN_PITCH_RAD: f64 = -1.48;
const MAX_PITCH_RAD: f64 = 1.48;
const MIN_DISTANCE_AU: f64 = 1e-5;
const MAX_DISTANCE_AU: f64 = 500.0;

/// Orbit camera operating in `f64` world space with a floating origin for GPU rendering.
#[derive(Debug, Clone)]
pub struct OrbitCamera {
    pub focus_origin_au: SimVec3,
    pub distance_au: f64,
    pub yaw_rad: f64,
    pub pitch_rad: f64,
    pub followed_body_id: Option<u64>,
    pub invert_controls: bool,
    pub fov_y_rad: f32,
    pub zoom_target_au: Option<f64>,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self::new(18.0)
    }
}

impl OrbitCamera {
    pub fn new(distance_au: f64) -> Self {
        Self {
            focus_origin_au: SimVec3::ZERO,
            distance_au: distance_au.clamp(MIN_DISTANCE_AU, MAX_DISTANCE_AU),
            yaw_rad: 0.35,
            pitch_rad: 0.55,
            followed_body_id: None,
            invert_controls: false,
            fov_y_rad: 50.0_f32.to_radians(),
            zoom_target_au: None,
        }
    }

    pub fn orbit_delta(&mut self, dx_px: f64, dy_px: f64) {
        self.yaw_rad += dx_px * 0.0055;
        let pitch_sign: f64 = if self.invert_controls { -1.0 } else { 1.0 };
        self.pitch_rad =
            (self.pitch_rad + pitch_sign * dy_px * 0.0055).clamp(MIN_PITCH_RAD, MAX_PITCH_RAD);
    }

    pub fn pan_delta(&mut self, dx_px: f64, dy_px: f64, viewport_height_px: f64) {
        let h = viewport_height_px.max(1.0);
        let world_per_px = (self.distance_au * 1.1) / h;
        let (sin_y, cos_y) = self.yaw_rad.sin_cos();
        let right = SimVec3::new(cos_y, sin_y, 0.0);
        let forward_xy = SimVec3::new(-sin_y, cos_y, 0.0);
        self.focus_origin_au -= right * (dx_px * world_per_px);
        self.focus_origin_au += forward_xy * (dy_px * world_per_px);
        self.followed_body_id = None;
    }

    /// Snap orbit focus onto `target_pos` (e.g., center of mass) and ensure a safe viewing distance.
    pub fn recenter_on(&mut self, target_pos: SimVec3, min_safe_distance_au: f64) {
        self.focus_origin_au = target_pos;
        self.followed_body_id = None;
        self.zoom_target_au = None;
        if self.distance_au < min_safe_distance_au {
            self.distance_au = min_safe_distance_au.clamp(MIN_DISTANCE_AU, MAX_DISTANCE_AU);
        }
    }

    pub fn zoom_scroll(&mut self, delta_y: f64) {
        if delta_y == 0.0 || !delta_y.is_finite() {
            return;
        }
        let factor = (delta_y * 0.14).exp();
        let base = self.zoom_target_au.unwrap_or(self.distance_au);
        self.zoom_target_au = Some((base * factor).clamp(MIN_DISTANCE_AU, MAX_DISTANCE_AU));
    }

    /// Focus camera onto a body and smoothly zoom to `standoff_au` (e.g. `1,000,000 km`).
    pub fn focus_and_zoom_to(&mut self, position: SimVec3, body_id: Option<u64>, standoff_au: f64) {
        self.focus_origin_au = position;
        self.followed_body_id = body_id;
        self.zoom_target_au = Some(standoff_au.clamp(MIN_DISTANCE_AU, MAX_DISTANCE_AU));
    }

    pub fn step(&mut self, dt_sec: f64, followed_pos: Option<SimVec3>) {
        if let Some(target_pos) = followed_pos {
            self.focus_origin_au = target_pos;
        }
        if let Some(target_dist) = self.zoom_target_au {
            let alpha = (dt_sec * 6.5).clamp(0.0, 1.0);
            self.distance_au += (target_dist - self.distance_au) * alpha;
            if (self.distance_au - target_dist).abs() / target_dist.max(1e-9) < 0.002 {
                self.distance_au = target_dist;
                self.zoom_target_au = None;
            }
        }
    }

    pub fn eye_world_au(&self) -> SimVec3 {
        let (sin_p, cos_p) = self.pitch_rad.sin_cos();
        let (sin_y, cos_y) = self.yaw_rad.sin_cos();
        SimVec3::new(
            self.focus_origin_au.x + self.distance_au * cos_p * sin_y,
            self.focus_origin_au.y - self.distance_au * cos_p * cos_y,
            self.focus_origin_au.z + self.distance_au * sin_p,
        )
    }

    pub fn to_render_view(&self, aspect: f32) -> CameraRenderView {
        let safe_aspect = aspect.max(0.1);
        let (sin_p, cos_p) = self.pitch_rad.sin_cos();
        let (sin_y, cos_y) = self.yaw_rad.sin_cos();
        let eye_rel = GlVec3::new(
            (self.distance_au * cos_p * sin_y) as f32,
            (-self.distance_au * cos_p * cos_y) as f32,
            (self.distance_au * sin_p) as f32,
        );
        let forward = (-eye_rel).normalize_or(GlVec3::Y);
        let right = forward.cross(GlVec3::Z).normalize_or(GlVec3::X);
        let up = right.cross(forward).normalize_or(GlVec3::Z);

        let (near, far) = dynamic_clip_planes(self.distance_au);
        let view = glam::camera::rh::view::look_at_mat4(eye_rel, GlVec3::ZERO, up);
        let proj =
            glam::camera::rh::proj::directx::perspective(self.fov_y_rad, safe_aspect, near, far);
        let view_proj = proj * view;
        let inv_view_proj = view_proj.inverse();

        CameraRenderView {
            origin_au: self.focus_origin_au,
            eye_rel,
            forward,
            right,
            up,
            view,
            proj,
            view_proj,
            inv_view_proj,
            reference_distance_au: self.distance_au,
            fov_y_rad: self.fov_y_rad,
            aspect: safe_aspect,
        }
    }
}

/// GPU-ready camera snapshot using a floating origin subtracted in `f64`.
#[derive(Debug, Copy, Clone)]
pub struct CameraRenderView {
    pub origin_au: SimVec3,
    pub eye_rel: GlVec3,
    pub forward: GlVec3,
    pub right: GlVec3,
    pub up: GlVec3,
    pub view: Mat4,
    pub proj: Mat4,
    pub view_proj: Mat4,
    pub inv_view_proj: Mat4,
    pub reference_distance_au: f64,
    pub fov_y_rad: f32,
    pub aspect: f32,
}

impl CameraRenderView {
    /// Construct a floating-origin render view directly from the first-person spaceship cockpit.
    pub fn from_spaceship(ship: &SpaceshipState, aspect: f32, fov_y_rad: f32) -> Self {
        let safe_aspect = aspect.max(0.1);
        let fwd_d = ship.forward_dir();
        let right_d = ship.right_dir();
        let forward =
            GlVec3::new(fwd_d.x as f32, fwd_d.y as f32, fwd_d.z as f32).normalize_or(GlVec3::Y);
        let right = GlVec3::new(right_d.x as f32, right_d.y as f32, right_d.z as f32)
            .normalize_or(GlVec3::X);
        let up = right.cross(forward).normalize_or(GlVec3::Z);

        let ref_dist = ship.cruise_speed_au_per_sec().max(0.01) * 4.0;
        let (near, far) = dynamic_clip_planes(ref_dist);
        let view = glam::camera::rh::view::look_at_mat4(GlVec3::ZERO, forward, up);
        let proj = glam::camera::rh::proj::directx::perspective(fov_y_rad, safe_aspect, near, far);
        let view_proj = proj * view;
        let inv_view_proj = view_proj.inverse();

        Self {
            origin_au: ship.position(),
            eye_rel: GlVec3::ZERO,
            forward,
            right,
            up,
            view,
            proj,
            view_proj,
            inv_view_proj,
            reference_distance_au: ref_dist,
            fov_y_rad,
            aspect: safe_aspect,
        }
    }

    /// Unproject a normalized device coordinate `(ndc_x, ndc_y)` into a world-relative ray.
    pub fn screen_ray(&self, ndc_x: f32, ndc_y: f32) -> (GlVec3, GlVec3) {
        let near_h = self.inv_view_proj * Vec4::new(ndc_x, ndc_y, 0.0, 1.0);
        let far_h = self.inv_view_proj * Vec4::new(ndc_x, ndc_y, 1.0, 1.0);
        let near_p = near_h.truncate() / near_h.w.max(1e-6);
        let far_p = far_h.truncate() / far_h.w.max(1e-6);
        let dir = (far_p - near_p).normalize_or(self.forward);
        (near_p, dir)
    }

    /// Project a camera-relative point into `[ndc_x, ndc_y, ndc_z]`, returning `None` if behind the camera.
    pub fn project_rel(&self, rel_pos: GlVec3) -> Option<[f32; 3]> {
        let clip = self.view_proj * rel_pos.extend(1.0);
        if clip.w <= 1e-6 {
            return None;
        }
        let inv_w = 1.0 / clip.w;
        Some([clip.x * inv_w, clip.y * inv_w, clip.z * inv_w])
    }
}

fn dynamic_clip_planes(reference_distance_au: f64) -> (f32, f32) {
    let near = (reference_distance_au * 2e-3).clamp(1e-6, 0.25) as f32;
    let far = (reference_distance_au * 200.0).max(120.0) as f32;
    (near, far)
}
