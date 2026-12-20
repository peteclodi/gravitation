use crate::body::Body;
use crate::config::PhysicsConfig;
use crate::units::G;
use crate::vec3::Vec3;

/// Qualitative classification of a placed or orbiting body's trajectory.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum OrbitClassification {
    StableCircular,
    BoundEllipse,
    UnstableOutsideHillSphere,
    EscapeTrajectory,
    CollisionCourse,
    FreeSpace,
}

/// Osculating two-body Keplerian orbital elements relative to a detected parent body.
#[derive(Clone, Debug, PartialEq)]
pub struct OrbitalElements {
    pub parent_id: u64,
    pub semi_major_axis_au: f64,
    pub eccentricity: f64,
    pub period_days: f64,
    pub periapsis_au: f64,
    pub apoapsis_au: f64,
    pub specific_energy: f64,
    pub hill_radius_au: Option<f64>,
    pub classification: OrbitClassification,
}

/// Auto-computed circular orbital velocity around the hierarchically dominant parent.
#[derive(Clone, Debug, PartialEq)]
pub struct AutoOrbitSolution {
    pub parent_index: usize,
    pub parent_id: u64,
    pub velocity: Vec3,
    pub circular_speed: f64,
    pub parent_recoil_delta_v: Vec3,
}

/// Real-time placement trajectory preview in both co-moving parent frame and world frame.
#[derive(Clone, Debug, PartialEq)]
pub struct OrbitPreview {
    pub classification: OrbitClassification,
    pub elements: Option<OrbitalElements>,
    pub comoving_points: Vec<Vec3>,
    pub world_points: Vec<Vec3>,
    pub snapped_to_circular: bool,
}

/// Estimate the Hill sphere radius of body `idx` relative to the strongest external attractor.
pub fn compute_hill_radius_au(bodies: &[Body], idx: usize) -> Option<f64> {
    let body = &bodies[idx];
    if body.mass <= 0.0 {
        return None;
    }

    let mut primary_idx = None;
    let mut best_accel = 0.0;
    for (j, other) in bodies.iter().enumerate() {
        if j == idx || other.mass <= body.mass {
            continue;
        }
        let d2 = body.position.distance_sq(other.position);
        if d2 > 0.0 {
            let accel = G * other.mass / d2;
            if accel > best_accel {
                best_accel = accel;
                primary_idx = Some(j);
            }
        }
    }

    let p_idx = primary_idx?;
    let d = body.position.distance(bodies[p_idx].position);
    Some(d * (body.mass / (3.0 * bodies[p_idx].mass)).cbrt())
}

/// Hierarchically identify the dominant parent body for a point in space,
/// optionally requiring Hill-sphere candidates to outweigh `new_mass`.
///
/// Checks innermost containing Hill sphere first (so placing the Moon near a moving Earth
/// selects Earth, not the Sun), falling back to strongest Newtonian acceleration `G M / r^2`.
pub fn find_dominant_parent_for_mass(
    bodies: &[Body],
    pos: Vec3,
    new_mass: f64,
) -> Option<(usize, Option<f64>)> {
    if bodies.is_empty() {
        return None;
    }

    let mut best_hill: Option<(usize, f64)> = None;
    for (i, body) in bodies.iter().enumerate() {
        if body.mass <= 0.0 || body.mass <= new_mass {
            continue;
        }
        if let Some(r_hill) = compute_hill_radius_au(bodies, i) {
            let d = pos.distance(body.position);
            if d > 0.0 && d <= r_hill {
                match best_hill {
                    None => best_hill = Some((i, r_hill)),
                    Some((_, current_r)) if r_hill < current_r => best_hill = Some((i, r_hill)),
                    _ => {}
                }
            }
        }
    }

    if let Some((idx, r_hill)) = best_hill {
        return Some((idx, Some(r_hill)));
    }

    let mut best_idx = None;
    let mut best_accel = 0.0;
    for (i, body) in bodies.iter().enumerate() {
        if body.mass <= 0.0 {
            continue;
        }
        let d2 = pos.distance_sq(body.position);
        if d2 > 0.0 {
            let accel = G * body.mass / d2;
            if accel > best_accel {
                best_accel = accel;
                best_idx = Some(i);
            }
        }
    }

    best_idx.map(|i| (i, compute_hill_radius_au(bodies, i)))
}

/// Hierarchically identify the dominant parent body for a massless point in space.
pub fn find_dominant_parent(bodies: &[Body], pos: Vec3) -> Option<(usize, Option<f64>)> {
    find_dominant_parent_for_mass(bodies, pos, 0.0)
}

/// Compute exact circular orbital velocity around the dominant hierarchical parent.
/// Returns `None` when the placed body outweighs its strongest neighbor so heavy intruders
/// (e.g., a 10 `M_sun` Black Hole dropped next to the Sun) enter at rest and pull lighter bodies in.
pub fn compute_auto_orbit_velocity(
    bodies: &[Body],
    pos: Vec3,
    new_mass: f64,
    retrograde: bool,
    orbital_normal: Vec3,
) -> Option<AutoOrbitSolution> {
    let (parent_index, _) = find_dominant_parent_for_mass(bodies, pos, new_mass)?;
    let parent = &bodies[parent_index];
    if new_mass > parent.mass {
        return None;
    }
    let r_vec = pos - parent.position;
    let r = r_vec.norm();
    if r <= 0.0 {
        return None;
    }

    let n_hat = orbital_normal.normalize_or_zero();
    let up = if n_hat.norm_sq() > 0.0 {
        n_hat
    } else {
        Vec3::UNIT_Z
    };
    let mut tangent = up.cross(r_vec).normalize_or_zero();
    if tangent.norm_sq() == 0.0 {
        tangent = Vec3::UNIT_X.cross(r_vec).normalize_or_zero();
    }
    if retrograde {
        tangent = -tangent;
    }

    let total_mass = parent.mass + new_mass.max(0.0);
    let mu = G * total_mass;
    let v_rel_circ = (mu / r).sqrt();
    // Split velocity in two-body CM frame so total linear momentum is conserved if recoil applied.
    let new_frac = parent.mass / total_mass;
    let parent_frac = new_mass.max(0.0) / total_mass;

    let velocity = parent.velocity + tangent * (v_rel_circ * new_frac);
    let parent_recoil_delta_v = -tangent * (v_rel_circ * parent_frac);

    Some(AutoOrbitSolution {
        parent_index,
        parent_id: parent.id,
        velocity,
        circular_speed: v_rel_circ,
        parent_recoil_delta_v,
    })
}

/// Apply a magnetic circular-orbit detent during manual slingshot dragging.
/// Returns `(adjusted_velocity, did_snap)`.
pub fn apply_circular_orbit_magnet(
    aim_velocity: Vec3,
    solution: &AutoOrbitSolution,
    snap_fraction: f64,
) -> (Vec3, bool) {
    let threshold = solution.circular_speed * snap_fraction.max(0.0);
    if aim_velocity.distance(solution.velocity) <= threshold {
        (solution.velocity, true)
    } else {
        (aim_velocity, false)
    }
}

/// Compute osculating two-body Keplerian orbital elements relative to `bodies[parent_idx]`.
pub fn analyze_orbital_elements(
    bodies: &[Body],
    parent_idx: usize,
    pos: Vec3,
    vel: Vec3,
    new_mass: f64,
    new_radius: f64,
) -> OrbitalElements {
    let parent = &bodies[parent_idx];
    let r_vec = pos - parent.position;
    let v_vec = vel - parent.velocity;
    let r = r_vec.norm();
    let v2 = v_vec.norm_sq();
    let mu = G * (parent.mass + new_mass.max(0.0));
    let hill_radius_au = compute_hill_radius_au(bodies, parent_idx);

    if r <= 0.0 || mu <= 0.0 {
        return OrbitalElements {
            parent_id: parent.id,
            semi_major_axis_au: f64::INFINITY,
            eccentricity: 0.0,
            period_days: f64::INFINITY,
            periapsis_au: 0.0,
            apoapsis_au: f64::INFINITY,
            specific_energy: 0.0,
            hill_radius_au,
            classification: OrbitClassification::FreeSpace,
        };
    }

    let specific_energy = 0.5 * v2 - mu / r;
    let h_vec = r_vec.cross(v_vec);
    let e_vec = v_vec.cross(h_vec) / mu - r_vec / r;
    let eccentricity = e_vec.norm();

    let semi_major_axis_au = if specific_energy.abs() > 1e-18 {
        -mu / (2.0 * specific_energy)
    } else {
        f64::INFINITY
    };

    let (periapsis_au, apoapsis_au, period_days) = if specific_energy < 0.0 {
        let a = semi_major_axis_au;
        let q = a * (1.0 - eccentricity);
        let q_max = a * (1.0 + eccentricity);
        let period = 2.0 * std::f64::consts::PI * (a * a * a / mu).sqrt();
        (q, q_max, period)
    } else {
        let h2 = h_vec.norm_sq();
        let q = if eccentricity > 1.0 && h2 > 0.0 {
            h2 / (mu * (1.0 + eccentricity))
        } else {
            r
        };
        (q, f64::INFINITY, f64::INFINITY)
    };

    let classification = if periapsis_au <= parent.radius + new_radius {
        OrbitClassification::CollisionCourse
    } else if specific_energy >= 0.0 {
        OrbitClassification::EscapeTrajectory
    } else if hill_radius_au.is_some_and(|rh| apoapsis_au > rh) {
        OrbitClassification::UnstableOutsideHillSphere
    } else if eccentricity < 0.05 {
        OrbitClassification::StableCircular
    } else {
        OrbitClassification::BoundEllipse
    };

    OrbitalElements {
        parent_id: parent.id,
        semi_major_axis_au,
        eccentricity,
        period_days,
        periapsis_au,
        apoapsis_au,
        specific_energy,
        hill_radius_au,
        classification,
    }
}

/// Integrate a lightweight preview of placing `ghost` into `bodies`, recording
/// trajectory points in both the parent's co-moving frame and the world frame.
pub fn predict_orbit_preview(
    bodies: &[Body],
    config: &PhysicsConfig,
    ghost: &Body,
    num_samples: usize,
    horizon_days: Option<f64>,
    snapped_to_circular: bool,
) -> OrbitPreview {
    const SUBSTEPS_PER_SAMPLE: usize = 8;
    let samples = num_samples.max(2);
    let Some((parent_idx, _)) = find_dominant_parent_for_mass(bodies, ghost.position, ghost.mass)
    else {
        return OrbitPreview {
            classification: OrbitClassification::FreeSpace,
            elements: None,
            comoving_points: Vec::new(),
            world_points: Vec::new(),
            snapped_to_circular,
        };
    };

    let elements = analyze_orbital_elements(
        bodies,
        parent_idx,
        ghost.position,
        ghost.velocity,
        ghost.mass,
        ghost.radius,
    );

    let default_horizon = if elements.period_days.is_finite() && elements.period_days > 0.0 {
        elements.period_days * 1.05
    } else {
        let r = ghost
            .position
            .distance(bodies[parent_idx].position)
            .max(1e-6);
        let mu = G * (bodies[parent_idx].mass + ghost.mass.max(0.0)).max(1e-12);
        2.0 * std::f64::consts::PI * (r * r * r / mu).sqrt()
    };
    let horizon = horizon_days.unwrap_or(default_horizon).max(1e-6);
    let dt_sample = horizon / (samples - 1) as f64;

    // Fast, strictly O(samples) two-body Velocity-Verlet integrator for `(parent, ghost)`.
    // Avoids cloning all N bodies or running unbounded adaptive IAS15 substeps on a massive
    // ghost body (e.g. a 10 M_sun Black Hole hovered near inner planets).
    let sub_dt = dt_sample / SUBSTEPS_PER_SAMPLE as f64;
    let parent = &bodies[parent_idx];
    let c = config.effective_c();
    let soft_sq = (parent.radius + ghost.radius).max(1e-4).powi(2);
    let capture_r =
        (parent.effective_capture_radius(c) + ghost.effective_capture_radius(c)).max(1e-5);

    let p_mass = parent.mass.max(0.0);
    let g_mass = ghost.mass.max(0.0);
    let mut p_pos = parent.position;
    let mut p_vel = parent.velocity;
    let mut g_pos = ghost.position;
    let mut g_vel = ghost.velocity;

    let two_body_accel = |pp: Vec3, gp: Vec3| -> (Vec3, Vec3) {
        let r = gp - pp;
        let inv_r3 = 1.0 / (r.norm_sq() + soft_sq).powf(1.5);
        (r * (G * g_mass * inv_r3), r * (-G * p_mass * inv_r3))
    };

    let (mut p_acc, mut g_acc) = two_body_accel(p_pos, g_pos);

    let mut comoving_points = Vec::with_capacity(samples);
    let mut world_points = Vec::with_capacity(samples);
    world_points.push(g_pos);
    comoving_points.push(g_pos - p_pos);

    let mut collided = false;
    for _ in 1..samples {
        for _ in 0..SUBSTEPS_PER_SAMPLE {
            p_vel += p_acc * (0.5 * sub_dt);
            g_vel += g_acc * (0.5 * sub_dt);
            p_pos += p_vel * sub_dt;
            g_pos += g_vel * sub_dt;
            let (next_pa, next_ga) = two_body_accel(p_pos, g_pos);
            p_acc = next_pa;
            g_acc = next_ga;
            p_vel += p_acc * (0.5 * sub_dt);
            g_vel += g_acc * (0.5 * sub_dt);

            if (g_pos - p_pos).norm() <= capture_r {
                collided = true;
                break;
            }
        }
        world_points.push(g_pos);
        comoving_points.push(g_pos - p_pos);
        if collided {
            break;
        }
    }

    let final_class = if collided {
        OrbitClassification::CollisionCourse
    } else {
        elements.classification
    };

    OrbitPreview {
        classification: final_class,
        elements: Some(elements),
        comoving_points,
        world_points,
        snapped_to_circular,
    }
}
