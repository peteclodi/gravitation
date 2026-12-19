use crate::body::{Body, BodyKind};
use crate::units::{schwarzschild_radius_au, G};
use crate::vec3::Vec3;

/// Instantaneous system-wide conservation and dynamical diagnostics.
#[derive(Clone, Debug, PartialEq)]
pub struct SystemDiagnostics {
    pub time_days: f64,
    pub kinetic_energy: f64,
    pub potential_energy: f64,
    pub total_energy: f64,
    pub linear_momentum: Vec3,
    pub angular_momentum: Vec3,
    pub barycenter: Vec3,
    pub total_mass: f64,
    pub relative_energy_drift: f64,
}

/// Compute exact Newtonian mechanical energy, linear momentum, angular momentum,
/// barycenter, and fractional energy drift relative to `initial_energy`.
pub fn compute_diagnostics(
    bodies: &[Body],
    time_days: f64,
    initial_energy: Option<f64>,
) -> SystemDiagnostics {
    let mut kinetic_energy = 0.0;
    let mut potential_energy = 0.0;
    let mut linear_momentum = Vec3::ZERO;
    let mut angular_momentum = Vec3::ZERO;
    let mut mass_pos = Vec3::ZERO;
    let mut total_mass = 0.0;

    let n = bodies.len();
    for i in 0..n {
        let bi = &bodies[i];
        let mi = bi.mass;
        if mi > 0.0 {
            kinetic_energy += 0.5 * mi * bi.velocity.norm_sq();
            let p = bi.velocity * mi;
            linear_momentum += p;
            angular_momentum += bi.position.cross(p);
            mass_pos += bi.position * mi;
            total_mass += mi;
        }

        for bj in &bodies[(i + 1)..n] {
            let mj = bj.mass;
            if mi > 0.0 && mj > 0.0 {
                let r = bi.position.distance(bj.position);
                if r > 0.0 {
                    potential_energy -= G * mi * mj / r;
                }
            }
        }
    }

    let barycenter = if total_mass > 0.0 {
        mass_pos / total_mass
    } else {
        Vec3::ZERO
    };
    let total_energy = kinetic_energy + potential_energy;
    let relative_energy_drift = match initial_energy {
        Some(e0) if e0.abs() > 0.0 => (total_energy - e0).abs() / e0.abs(),
        _ => 0.0,
    };

    SystemDiagnostics {
        time_days,
        kinetic_energy,
        potential_energy,
        total_energy,
        linear_momentum,
        angular_momentum,
        barycenter,
        total_mass,
        relative_energy_drift,
    }
}

/// Smooth gravitational potential `Phi(x)` for spacetime fabric curvature embedding.
///
/// Outside each body's radius `R`: exterior Newtonian/Schwarzschild `-G M / r`.
/// Inside `R`: smooth constant-density interior solution `-G M / (2 R) * (3 - r^2 / R^2)`.
/// For black holes, deepens smoothly toward the Schwarzschild horizon throat `r_s`.
pub fn gravitational_potential_at(bodies: &[Body], point: Vec3, c_au_per_day: f64) -> f64 {
    let mut phi = 0.0;
    for body in bodies {
        if body.mass <= 0.0 {
            continue;
        }
        let r = point.distance(body.position);
        let r_floor = if body.kind == BodyKind::BlackHole {
            schwarzschild_radius_au(body.mass, c_au_per_day).max(1e-12)
        } else {
            body.radius.max(1e-12)
        };
        if r >= r_floor {
            phi -= G * body.mass / r;
        } else {
            let ratio = r / r_floor;
            phi -= (G * body.mass / (2.0 * r_floor)) * (3.0 - ratio * ratio);
        }
    }
    phi
}

/// Compute a live dimensionless proxy for the outgoing quadrupole gravitational-wave
/// strain polarizations `(h_plus, h_cross)` evaluated in the orbital x-y plane.
pub fn quadrupole_strain_components(bodies: &[Body], c_au_per_day: f64) -> (f64, f64) {
    let mut q_xx = 0.0;
    let mut q_yy = 0.0;
    let mut q_xy = 0.0;

    // Leading-order second time derivative of mass quadrupole moment:
    // d^2/dt^2 (m x_i x_j) = 2 m v_i v_j + m (x_i a_j + a_i x_j)
    // Approximate a_i from instantaneous Newtonian pairwise gravity.
    let n = bodies.len();
    let mut acc = vec![Vec3::ZERO; n];
    for i in 0..n {
        for j in (i + 1)..n {
            let d = bodies[i].position - bodies[j].position;
            let r2 = d.norm_sq();
            if r2 > 0.0 {
                let inv_r3 = 1.0 / (r2 * r2.sqrt());
                acc[i] -= d * (G * bodies[j].mass * inv_r3);
                acc[j] += d * (G * bodies[i].mass * inv_r3);
            }
        }
    }

    for (i, b) in bodies.iter().enumerate() {
        if b.mass <= 0.0 {
            continue;
        }
        let m = b.mass;
        q_xx += m * (2.0 * b.velocity.x * b.velocity.x + 2.0 * b.position.x * acc[i].x);
        q_yy += m * (2.0 * b.velocity.y * b.velocity.y + 2.0 * b.position.y * acc[i].y);
        q_xy += m
            * (2.0 * b.velocity.x * b.velocity.y
                + b.position.x * acc[i].y
                + b.position.y * acc[i].x);
    }

    let c4 = c_au_per_day.powi(4);
    let scale = 2.0 * G / c4;
    let h_plus = scale * (q_xx - q_yy);
    let h_cross = scale * (2.0 * q_xy);
    (h_plus, h_cross)
}
