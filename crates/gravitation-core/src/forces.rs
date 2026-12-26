use crate::config::{PhysicsConfig, RelativityMode};
use crate::units::G;
use crate::vec3::Vec3;

/// Cached pairwise separation geometry reused across Newtonian, 1PN EIH, and 2.5PN passes.
#[derive(Copy, Clone, Debug, Default)]
pub struct PairGeom {
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
    pub inv_r: f64,
    pub inv_r2: f64,
}

/// Pre-allocated scratch buffers for zero-allocation force evaluations inside IAS15.
#[derive(Clone, Debug, Default)]
pub struct ForceWorkspace {
    pub acc_newton: Vec<Vec3>,
    pub potentials: Vec<f64>,
    pub v_sq: Vec<f64>,
    pub pairs: Vec<PairGeom>,
}

impl ForceWorkspace {
    pub fn ensure_len(&mut self, n: usize) {
        if self.acc_newton.len() != n {
            self.acc_newton.resize(n, Vec3::ZERO);
            self.potentials.resize(n, 0.0);
            self.v_sq.resize(n, 0.0);
        }
        let pair_count = n * n.saturating_sub(1) / 2;
        if self.pairs.len() != pair_count {
            self.pairs.resize(pair_count, PairGeom::default());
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
    compute_accelerations_impl(
        masses,
        positions,
        None,
        velocities,
        config,
        workspace,
        acc_out,
        dtau_dt_out,
    );
}

/// Evaluate gravitational accelerations using compensated base positions plus
/// small offsets (`base + comp + delta`) so pairwise separations `x_i - x_j`
/// avoid catastrophic cancellation for tightly bound satellites at large
/// heliocentric radii (e.g., Io orbiting Jupiter beyond `4 AU`).
#[allow(clippy::too_many_arguments)]
pub fn compute_accelerations_with_offsets(
    masses: &[f64],
    base_positions: &[Vec3],
    comp_positions: &[Vec3],
    delta_positions: &[Vec3],
    velocities: &[Vec3],
    config: &PhysicsConfig,
    workspace: &mut ForceWorkspace,
    acc_out: &mut [Vec3],
    dtau_dt_out: &mut [f64],
) {
    debug_assert_eq!(comp_positions.len(), masses.len());
    debug_assert_eq!(delta_positions.len(), masses.len());
    compute_accelerations_impl(
        masses,
        base_positions,
        Some((comp_positions, delta_positions)),
        velocities,
        config,
        workspace,
        acc_out,
        dtau_dt_out,
    );
}

#[allow(clippy::too_many_arguments)]
fn compute_accelerations_impl(
    masses: &[f64],
    positions: &[Vec3],
    offsets: Option<(&[Vec3], &[Vec3])>,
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
    let cache_pairs = config.relativity_mode != RelativityMode::NewtonianOnly;
    let mut pair_idx = 0_usize;
    for i in 0..n {
        let mi = masses[i];
        let pi = positions[i];
        for j in (i + 1)..n {
            let mj = masses[j];
            if mi == 0.0 && mj == 0.0 {
                if cache_pairs {
                    workspace.pairs[pair_idx] = PairGeom::default();
                    pair_idx += 1;
                }
                continue;
            }
            let x_ij = if let Some((comp, delta)) = offsets {
                (pi - positions[j]) + ((comp[i] - comp[j]) + (delta[i] - delta[j]))
            } else {
                pi - positions[j]
            };
            let r2 = x_ij.norm_sq();
            if r2 <= 0.0 {
                if cache_pairs {
                    workspace.pairs[pair_idx] = PairGeom::default();
                    pair_idx += 1;
                }
                continue;
            }
            let inv_r2 = 1.0 / r2;
            let inv_r = inv_r2.sqrt();
            let inv_r3 = inv_r * inv_r2;

            if cache_pairs {
                workspace.pairs[pair_idx] = PairGeom {
                    dx: x_ij.x,
                    dy: x_ij.y,
                    dz: x_ij.z,
                    inv_r,
                    inv_r2,
                };
                pair_idx += 1;
            }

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

    if !cache_pairs {
        return;
    }

    // 3. 1PN Einstein-Infeld-Hoffmann (EIH) equations of motion (harmonic gauge),
    //    reusing cached pairwise geometry with zero extra sqrts or divisions.
    pair_idx = 0;
    for i in 0..n {
        let mi = masses[i];
        let vi = velocities[i];
        let vi2 = workspace.v_sq[i];
        let ui = workspace.potentials[i];
        let ai_n = workspace.acc_newton[i];

        for j in (i + 1)..n {
            let geom = workspace.pairs[pair_idx];
            pair_idx += 1;
            if geom.inv_r == 0.0 {
                continue;
            }
            let mj = masses[j];
            let x_ij = Vec3::new(geom.dx, geom.dy, geom.dz);
            let n_ij = x_ij * geom.inv_r;

            let vj = velocities[j];
            let vj2 = workspace.v_sq[j];
            let uj = workspace.potentials[j];
            let aj_n = workspace.acc_newton[j];

            let vi_dot_vj = vi.dot(vj);
            let n_dot_vi = n_ij.dot(vi);
            let n_dot_vj = n_ij.dot(vj);
            let v_rel = vi - vj;

            if mj != 0.0 {
                let x_dot_aj = x_ij.dot(aj_n);
                let radial_i = -vi2 - 2.0 * vj2
                    + 4.0 * vi_dot_vj
                    + 1.5 * n_dot_vj * n_dot_vj
                    + 4.0 * ui
                    + uj
                    + 0.5 * x_dot_aj;
                let vel_i = 4.0 * n_dot_vi - 3.0 * n_dot_vj;
                let gmj_over_r = G * mj * geom.inv_r;
                let gmj_over_r2 = G * mj * geom.inv_r2;
                let a1pn_i = n_ij * (gmj_over_r2 * radial_i)
                    + v_rel * (gmj_over_r2 * vel_i)
                    + aj_n * (3.5 * gmj_over_r);
                acc_out[i] += a1pn_i * inv_c2;
            }

            if mi != 0.0 {
                // Antisymmetric swap (i <-> j): x_ji = -x_ij, n_ji = -n_ij, v_ji = -v_rel.
                let x_dot_ai = x_ij.dot(ai_n);
                let radial_j =
                    -vj2 - 2.0 * vi2 + 4.0 * vi_dot_vj + 1.5 * n_dot_vi * n_dot_vi + 4.0 * uj + ui
                        - 0.5 * x_dot_ai;
                let vel_j = 4.0 * n_dot_vj - 3.0 * n_dot_vi;
                let gmi_over_r = G * mi * geom.inv_r;
                let gmi_over_r2 = G * mi * geom.inv_r2;
                let a1pn_j = -n_ij * (gmi_over_r2 * radial_j)
                    + v_rel * (gmi_over_r2 * vel_j)
                    + ai_n * (3.5 * gmi_over_r);
                acc_out[j] += a1pn_j * inv_c2;
            }
        }
    }

    if config.relativity_mode == RelativityMode::PostNewtonian1PN {
        return;
    }

    // 4. 2.5PN Damour-Deruelle gravitational radiation reaction (harmonic gauge),
    //    reusing cached pairwise geometry with zero extra sqrts or divisions.
    let inv_c5 = inv_c2 * inv_c2 / c;
    pair_idx = 0;
    for i in 0..n {
        let mi = masses[i];
        let vi = velocities[i];

        for j in (i + 1)..n {
            let geom = workspace.pairs[pair_idx];
            pair_idx += 1;
            if mi == 0.0 || geom.inv_r == 0.0 {
                continue;
            }
            let mj = masses[j];
            if mj == 0.0 {
                continue;
            }
            let x_ij = Vec3::new(geom.dx, geom.dy, geom.dz);
            let n_vec = x_ij * geom.inv_r;
            let inv_r3 = geom.inv_r * geom.inv_r2;

            let v_vec = vi - velocities[j];
            let v2 = v_vec.norm_sq();
            let r_dot = n_vec.dot(v_vec);

            let m_tot = mi + mj;
            let nu = (mi * mj) / (m_tot * m_tot);
            let gm = G * m_tot;
            let gm_over_r = gm * geom.inv_r;

            let prefactor = 1.6 * (gm * gm) * nu * inv_r3 * inv_c5;
            let a_rel = prefactor
                * (n_vec * (r_dot * (3.0 * v2 + (17.0 / 3.0) * gm_over_r))
                    - v_vec * (v2 + 3.0 * gm_over_r));

            acc_out[i] += a_rel * (mj / m_tot);
            acc_out[j] -= a_rel * (mi / m_tot);
        }
    }
}
