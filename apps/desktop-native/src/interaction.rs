//! 3D ray picking, drag-and-drop plane intersection, slingshot circular-orbit snap,
//! and multi-touch gesture tracking for native desktop & touchscreen devices.
#![allow(clippy::cast_possible_truncation)]

use std::collections::HashMap;

use glam::Vec3 as GlVec3;
use gravitation_render_wgpu::CameraRenderView;
use gravitation_sim::gravitation_core::{
    apply_circular_orbit_magnet, compute_auto_orbit_velocity, Body, BodyKind, OrbitClassification,
    Vec3 as SimVec3,
};
use gravitation_sim::{compute_exhibit_radius_au, SimRuntime};

/// Pointer movement threshold before a click turns into a drag-and-drop move.
pub const DRAG_THRESHOLD_PX: f64 = 6.0;

/// Convert window pixel coordinates into normalized device coordinates `[-1, 1]`.
pub fn screen_to_ndc(px_x: f64, px_y: f64, width: f64, height: f64) -> (f32, f32) {
    let w = width.max(1.0);
    let h = height.max(1.0);
    let ndc_x = (px_x / w) * 2.0 - 1.0;
    let ndc_y = 1.0 - (px_y / h) * 2.0;
    (ndc_x as f32, ndc_y as f32)
}

/// Ray-sphere pick the closest body in the viewport along the ray through `(ndc_x, ndc_y)`.
pub fn pick_body_at_ndc(
    runtime: &SimRuntime,
    camera: &CameraRenderView,
    ndc_x: f32,
    ndc_y: f32,
) -> Option<u64> {
    let (ray_origin, ray_dir) = camera.screen_ray(ndc_x, ndc_y);
    let mut best_hit: Option<(u64, f32)> = None;

    for b in runtime.bodies() {
        let rel_d = b.position - camera.origin_au;
        let center = GlVec3::new(rel_d.x as f32, rel_d.y as f32, rel_d.z as f32);
        let display_r =
            compute_exhibit_radius_au(b.kind, b.radius, camera.reference_distance_au) as f32;
        let hit_r = display_r.max((camera.reference_distance_au as f32) * 0.018) * 1.25;

        let oc = ray_origin - center;
        let proj = oc.dot(ray_dir);
        let c = oc.dot(oc) - hit_r * hit_r;
        let disc = proj * proj - c;
        if disc < 0.0 {
            continue;
        }
        let sqrt_d = disc.sqrt();
        let t0 = -proj - sqrt_d;
        let t1 = -proj + sqrt_d;
        let t = if t0 > 0.0 {
            t0
        } else if t1 > 0.0 {
            t1
        } else {
            continue;
        };

        if best_hit.is_none_or(|(_, best_t)| t < best_t) {
            best_hit = Some((b.id, t));
        }
    }

    best_hit.map(|(id, _)| id)
}

/// Intersect the camera ray at `(ndc_x, ndc_y)` with the world horizontal plane `z = plane_z_au`.
pub fn intersect_horizontal_plane(
    camera: &CameraRenderView,
    ndc_x: f32,
    ndc_y: f32,
    plane_z_au: f64,
) -> Option<SimVec3> {
    let (ray_origin, ray_dir) = camera.screen_ray(ndc_x, ndc_y);
    if ray_dir.z.abs() < 1e-5 {
        return None;
    }
    let rel_plane_z = (plane_z_au - camera.origin_au.z) as f32;
    let t = (rel_plane_z - ray_origin.z) / ray_dir.z;
    if t <= 0.0 {
        return None;
    }
    let max_t = (camera.reference_distance_au * 12.0).max(1.0) as f32;
    let clamped_t = t.min(max_t);
    let hit_rel = ray_origin + ray_dir * clamped_t;
    Some(SimVec3::new(
        camera.origin_au.x + f64::from(hit_rel.x),
        camera.origin_au.y + f64::from(hit_rel.y),
        plane_z_au,
    ))
}

/// Color-code orbital preview trajectories matching the Web HUD.
pub fn preview_color_for_classification(class: OrbitClassification, snapped: bool) -> [f32; 4] {
    if snapped {
        return [0.30, 1.0, 0.62, 0.95];
    }
    match class {
        OrbitClassification::StableCircular => [0.30, 1.0, 0.62, 0.92],
        OrbitClassification::BoundEllipse => [0.36, 0.78, 1.0, 0.90],
        OrbitClassification::UnstableOutsideHillSphere => [1.0, 0.82, 0.40, 0.90],
        OrbitClassification::EscapeTrajectory => [1.0, 0.62, 0.26, 0.90],
        OrbitClassification::CollisionCourse => [1.0, 0.36, 0.36, 0.95],
        OrbitClassification::FreeSpace => [0.78, 0.83, 0.91, 0.82],
    }
}

/// Compute slingshot launch velocity with smart circular-orbit magnetic snap and populate preview buffers.
pub fn compute_slingshot_velocity_and_preview(
    runtime: &mut SimRuntime,
    kind: BodyKind,
    anchor_au: SimVec3,
    drag_world_au: SimVec3,
    ref_distance_au: f64,
) -> (SimVec3, OrbitClassification, bool) {
    let probe = Body::from_preset(0, kind, SimVec3::ZERO, SimVec3::ZERO);
    let pull = anchor_au - drag_world_au;

    let auto_sol = compute_auto_orbit_velocity(
        runtime.bodies(),
        anchor_au,
        probe.mass,
        false,
        SimVec3::UNIT_Z,
    );
    let vel_scale = if let Some(ref sol) = auto_sol {
        let visual_ref = (ref_distance_au * 0.22).max(1e-4);
        sol.circular_speed / visual_ref
    } else {
        0.035 / ref_distance_au.max(0.05).sqrt()
    };

    let raw_vel = SimVec3::new(pull.x * vel_scale, pull.y * vel_scale, 0.0);
    let (snapped_vel, snapped) = if let Some(ref sol) = auto_sol {
        apply_circular_orbit_magnet(raw_vel, sol, 0.14)
    } else {
        (raw_vel, false)
    };
    let class = runtime.predict_placement(kind, anchor_au, snapped_vel, 96, snapped);
    (snapped_vel, class, snapped)
}

/// Extract world-space `Vec3` points from `SimRuntime::preview_world_f32`.
pub fn extract_preview_world_points(runtime: &SimRuntime) -> Vec<SimVec3> {
    let flat = runtime.preview_world_f32();
    let count = flat.len() / 3;
    let mut pts = Vec::with_capacity(count);
    for i in 0..count {
        let b = i * 3;
        pts.push(SimVec3::new(
            f64::from(flat[b]),
            f64::from(flat[b + 1]),
            f64::from(flat[b + 2]),
        ));
    }
    pts
}

/// Output delta computed when a two-finger touch pinch/pan gesture updates.
#[derive(Debug, Copy, Clone, Default)]
pub struct PinchPanDelta {
    pub zoom_scroll_delta: f64,
    pub pan_dx: f64,
    pub pan_dy: f64,
}

/// Tracks active touch points for touchscreen laptops, Chromebooks, and tablets.
#[derive(Debug, Default)]
pub struct MultiTouchTracker {
    points: HashMap<u64, (f64, f64)>,
    prev_pinch_dist: Option<f64>,
    prev_centroid: Option<(f64, f64)>,
}

impl MultiTouchTracker {
    pub fn active_count(&self) -> usize {
        self.points.len()
    }

    pub fn on_start(&mut self, id: u64, x: f64, y: f64) {
        self.points.insert(id, (x, y));
        self.reseed_two_finger();
    }

    pub fn on_move(&mut self, id: u64, x: f64, y: f64) -> Option<PinchPanDelta> {
        self.points.insert(id, (x, y));
        if self.points.len() < 2 {
            return None;
        }
        let mut iter = self.points.values();
        let &(x0, y0) = iter.next()?;
        let &(x1, y1) = iter.next()?;
        let dist = (x1 - x0).hypot(y1 - y0).max(1.0);
        let cx = f64::midpoint(x0, x1);
        let cy = f64::midpoint(y0, y1);

        let delta = match (self.prev_pinch_dist, self.prev_centroid) {
            (Some(prev_d), Some((pcx, pcy))) => {
                // Pinching apart (dist > prev_d) zooms in (negative scroll delta).
                let ratio = prev_d / dist;
                let scroll = ratio.ln() * 7.0;
                Some(PinchPanDelta {
                    zoom_scroll_delta: scroll,
                    pan_dx: cx - pcx,
                    pan_dy: cy - pcy,
                })
            }
            _ => None,
        };
        self.prev_pinch_dist = Some(dist);
        self.prev_centroid = Some((cx, cy));
        delta
    }

    pub fn on_end(&mut self, id: u64) {
        self.points.remove(&id);
        self.reseed_two_finger();
    }

    fn reseed_two_finger(&mut self) {
        if self.points.len() >= 2 {
            let mut iter = self.points.values();
            if let (Some(&(x0, y0)), Some(&(x1, y1))) = (iter.next(), iter.next()) {
                self.prev_pinch_dist = Some((x1 - x0).hypot(y1 - y0).max(1.0));
                self.prev_centroid = Some((f64::midpoint(x0, x1), f64::midpoint(y0, y1)));
            }
        } else {
            self.prev_pinch_dist = None;
            self.prev_centroid = None;
        }
    }
}
