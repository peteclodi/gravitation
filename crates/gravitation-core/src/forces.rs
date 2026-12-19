use crate::config::{PhysicsConfig, RelativityMode};
use crate::units::G;
use crate::vec3::Vec3;

/// Pre-allocated scratch buffers for zero-allocation force evaluations inside IAS15.
#[derive(Clone, Debug, Default)]
pub struct ForceWorkspace {
    pub acc_newton: Vec<Vec3>,
    pub potentials: Vec<f64>,
    pub v_sq: Vec<f64>,
}

impl ForceWorkspace {
    pub fn ensure_len(&mut self, n: usize) {
        if self.acc_newton.len() != n {
            self.acc_newton.resize(n, Vec3::ZERO);
            self.potentials.resize(n, 0.0);
            self.v_sq.resize(n, 0.0);
        }
    }
}

/// Evaluate gravitational accelerations (Newtonian + optional 1PN EIH + 2.5PN RR)
/// and instantaneous proper-time rates `d(tau) / dt` for all bodies.
///
/// Writes directly into `acc_out` and `dtau_dt_out` without allocating in steady state.
pub fn compute_accelerations(
    masses: &[f64],
    positions: &[Vec3],
    velocities: &[Vec3],
    config: &PhysicsConfig,
    workspace: &mut ForceWorkspace,
    acc_out: &mut [Vec3],
    dtau_dt_out: &mut [f64],
) {
    let n = masses.len();
    debug_assert_eq!(positions.len(), n);
    debug_assert_eq!(velocities.len(), n);
    debug_assert_eq!(acc_out.len(), n);
    debug_assert_eq!(dtau_dt_out.len(), n);

    workspace.ensure_len(n);

    for i in 0..n {
        workspace.acc_newton[i] = Vec3::ZERO;
        workspace.potentials[i] = 0.0;
        workspace.v_sq[i] = velocities[i].norm_sq();
    }

    // 1. Symmetrized pairwise Newtonian gravity (exact Newton 3rd law).
    for i in 0..n {
        let mi = masses[i];
        let pi = positions[i];
        for j in (i + 1)..n {
            let mj = masses[j];
            if mi == 0.0 && mj == 0.0 {
                continue;
            }
            let x_ij = pi - positions[j];
            let r2 = x_ij.norm_sq();
            if r2 <= 0.0 {
                continue;
            }
            let r = r2.sqrt();
            let inv_r = 1.0 / r;
            let inv_r3 = inv_r / r2;

            if mj != 0.0 {
                let g_mj = G * mj;
                workspace.acc_newton[i] -= x_ij * (g_mj * inv_r3);
                workspace.potentials[i] += g_mj * inv_r;
            }
            if mi != 0.0 {
                let g_mi = G * mi;
                workspace.acc_newton[j] += x_ij * (g_mi * inv_r3);
                workspace.potentials[j] += g_mi * inv_r;
            }
        }
    }

    acc_out.copy_from_slice(&workspace.acc_newton);

    let c = config.effective_c();
    let inv_c2 = 1.0 / (c * c);

    // 2. Relativistic proper-time dilation rate:
    //    d(tau)/dt = sqrt(max(0, 1 - 2*U_i/c^2 - v_i^2/c^2))
    //    Exact Schwarzschild in static limit; accurate to O(c^-2) in motion.
    for i in 0..n {
        let radicand = 1.0 - (2.0 * workspace.potentials[i] + workspace.v_sq[i]) * inv_c2;
        dtau_dt_out[i] = radicand.max(0.0).sqrt();
    }

    if config.relativity_mode == RelativityMode::NewtonianOnly {
        return;
    }

    // 3. 1PN Einstein-Infeld-Hoffmann (EIH) equations of motion (harmonic gauge).
    for i in 0..n {
        let pi = positions[i];
        let vi = velocities[i];
        let vi2 = workspace.v_sq[i];
        let ui = workspace.potentials[i];
        let mut a1pn = Vec3::ZERO;

        for j in 0..n {
            if i == j {
                continue;
            }
            let mj = masses[j];
            if mj == 0.0 {
                continue;
            }

            let x_ij = pi - positions[j];
            let r2 = x_ij.norm_sq();
            if r2 <= 0.0 {
                continue;
            }
            let r = r2.sqrt();
            let inv_r = 1.0 / r;
            let inv_r2 = 1.0 / r2;
            let n_ij = x_ij * inv_r;

            let vj = velocities[j];
            let vj2 = workspace.v_sq[j];
            let uj = workspace.potentials[j];
            let aj_n = workspace.acc_newton[j];

            let vi_dot_vj = vi.dot(vj);
            let n_dot_vj = n_ij.dot(vj);
            let x_dot_aj = x_ij.dot(aj_n);

            let radial_coeff = -vi2 - 2.0 * vj2
                + 4.0 * vi_dot_vj
                + 1.5 * n_dot_vj * n_dot_vj
                + 4.0 * ui
                + uj
                + 0.5 * x_dot_aj;

            let vel_coeff = n_ij.dot(4.0 * vi - 3.0 * vj);
            let gmj_over_r = G * mj * inv_r;
            let gmj_over_r2 = G * mj * inv_r2;

            a1pn += n_ij * (gmj_over_r2 * radial_coeff)
                + (vi - vj) * (gmj_over_r2 * vel_coeff)
                + aj_n * (3.5 * gmj_over_r);
        }

        acc_out[i] += a1pn * inv_c2;
    }

    if config.relativity_mode == RelativityMode::PostNewtonian1PN {
        return;
    }

    // 4. 2.5PN Damour-Deruelle gravitational radiation reaction (harmonic gauge).
    let inv_c5 = inv_c2 * inv_c2 / c;
    for i in 0..n {
        let mi = masses[i];
        if mi == 0.0 {
            continue;
        }
        let pi = positions[i];
        let vi = velocities[i];

        for j in (i + 1)..n {
            let mj = masses[j];
            if mj == 0.0 {
                continue;
            }
            let r_vec = pi - positions[j];
            let r2 = r_vec.norm_sq();
            if r2 <= 0.0 {
                continue;
            }
            let r = r2.sqrt();
            let inv_r = 1.0 / r;
            let inv_r3 = inv_r / r2;
            let n_vec = r_vec * inv_r;

            let v_vec = vi - velocities[j];
            let v2 = v_vec.norm_sq();
            let r_dot = n_vec.dot(v_vec);

            let m_tot = mi + mj;
            let nu = (mi * mj) / (m_tot * m_tot);
            let gm = G * m_tot;
            let gm_over_r = gm * inv_r;

            let prefactor = 1.6 * (gm * gm) * nu * inv_r3 * inv_c5;
            let a_rel = prefactor
                * (n_vec * (r_dot * (3.0 * v2 + (17.0 / 3.0) * gm_over_r))
                    - v_vec * (v2 + 3.0 * gm_over_r));

            acc_out[i] += a_rel * (mj / m_tot);
            acc_out[j] -= a_rel * (mi / m_tot);
        }
    }
}
