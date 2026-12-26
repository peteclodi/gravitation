//! 15th-order adaptive implicit Gauss-Radau integrator (IAS15, Everhart 1985 / Rein & Spiegel 2015).
//!
//! Supports arbitrary velocity-dependent forces (mandatory for 1PN EIH and 2.5PN radiation reaction)
//! and uses compensated summation to achieve near machine-precision conservation.

use std::sync::OnceLock;

use crate::body::Body;
use crate::config::PhysicsConfig;
use crate::forces::{compute_accelerations, compute_accelerations_with_offsets, ForceWorkspace};
use crate::vec3::{compensated_add, compensated_add_vec3, Vec3};

const MAX_ITERATIONS: usize = 12;
const CONVERGENCE_TOL: f64 = 1e-15;
const SAFETY_FACTOR: f64 = 0.25;
const MAX_STEP_GROWTH: f64 = 4.0;
const MIN_STEP_SHRINK: f64 = 0.25;
const MAX_STEP_RETRIES: usize = 24;

/// Exact constants derived once from the 8-node left-endpoint Gauss-Radau rule on `[0, 1]`.
struct RadauTables {
    /// Substep nodes `h[0] = 0 < h[1] < ... < h[7] < 1`.
    h: [f64; 8],
    /// Quadrature weights satisfying `sum_j w[j] * p(h[j]) == integral_0^1 p(h) dh` up to deg 14.
    w: [f64; 8],
    /// Conversion from Newton divided differences `g` to power-series coefficients `b`:
    /// `b[i] = sum_{j=i..7} c[j][i] * g[j]`.
    c: [[f64; 7]; 7],
    /// Precomputed reciprocal node gaps `1.0 / (h[k] - h[m])` for `k > m`.
    inv_diff: [[f64; 8]; 8],
    /// Exact powers `h[k]^(m+1)` for `k = 1..8`, `m = 0..7` used inside substep predictions.
    h_pow: [[f64; 7]; 8],
    /// Binomial matrix `binom[k+1][m+1]` for Taylor-shifting `b` across steps.
    shift_binom: [[f64; 7]; 7],
}

fn legendre_and_deriv(n: usize, x: f64) -> (f64, f64) {
    if n == 0 {
        return (1.0, 0.0);
    }
    if n == 1 {
        return (x, 1.0);
    }
    let mut p_prev = 1.0;
    let mut p_curr = x;
    let mut d_prev = 0.0;
    let mut d_curr = 1.0;
    for k in 1..n {
        let kf = k as f64;
        let denom = kf + 1.0;
        let p_next = ((2.0 * kf + 1.0) * x * p_curr - kf * p_prev) / denom;
        let d_next = ((2.0 * kf + 1.0) * (p_curr + x * d_curr) - kf * d_prev) / denom;
        p_prev = p_curr;
        p_curr = p_next;
        d_prev = d_curr;
        d_curr = d_next;
    }
    (p_curr, d_curr)
}

fn compute_radau_nodes() -> [f64; 8] {
    // Left-endpoint 8-node Gauss-Radau nodes on [-1, 1] are roots of P_8(x) + P_7(x) = 0.
    // x = -1 corresponds to h[0] = 0.
    let mut h = [0.0; 8];
    let mut roots_found: Vec<f64> = Vec::with_capacity(7);

    // Find all 7 roots in (-1, 1) using Chebyshev-like initial guesses + Newton-Raphson.
    let scan_steps: u32 = 4096;
    let dx = 2.0 / f64::from(scan_steps);
    let eval_f = |x: f64| -> (f64, f64) {
        let (p7, d7) = legendre_and_deriv(7, x);
        let (p8, d8) = legendre_and_deriv(8, x);
        (p7 + p8, d7 + d8)
    };

    let mut x_prev = -1.0 + 1e-4;
    let (mut f_prev, _) = eval_f(x_prev);
    for i in 1..scan_steps {
        let x_curr = -1.0 + (f64::from(i) + 0.5) * dx;
        if x_curr >= 1.0 {
            break;
        }
        let (f_curr, _) = eval_f(x_curr);
        if f_prev * f_curr <= 0.0 {
            let mut x = f64::midpoint(x_prev, x_curr);
            for _ in 0..60 {
                let (f, df) = eval_f(x);
                let step = f / df;
                x -= step;
                if step.abs() <= 1e-16 * (1.0 + x.abs()) {
                    break;
                }
            }
            if x > -1.0 + 1e-9 && x < 1.0 {
                roots_found.push(x);
            }
        }
        x_prev = x_curr;
        f_prev = f_curr;
    }

    assert_eq!(
        roots_found.len(),
        7,
        "Expected exactly 7 positive Gauss-Radau roots"
    );
    roots_found.sort_by(f64::total_cmp);
    for (idx, x) in roots_found.iter().enumerate() {
        h[idx + 1] = 0.5 * (1.0 + x);
    }
    h
}

fn solve_linear_8x8(mut a: [[f64; 8]; 8], mut rhs: [f64; 8]) -> [f64; 8] {
    for col in 0..8 {
        let mut pivot_row = col;
        let mut pivot_val = a[col][col].abs();
        for (row, a_row) in a.iter().enumerate().skip(col + 1) {
            let val = a_row[col].abs();
            if val > pivot_val {
                pivot_val = val;
                pivot_row = row;
            }
        }
        if pivot_row != col {
            a.swap(col, pivot_row);
            rhs.swap(col, pivot_row);
        }
        let diag = a[col][col];
        for row in (col + 1)..8 {
            let factor = a[row][col] / diag;
            a[row][col] = 0.0;
            for k in (col + 1)..8 {
                a[row][k] -= factor * a[col][k];
            }
            rhs[row] -= factor * rhs[col];
        }
    }

    let mut x = [0.0; 8];
    for row in (0..8).rev() {
        let mut sum = rhs[row];
        for k in (row + 1)..8 {
            sum -= a[row][k] * x[k];
        }
        x[row] = sum / a[row][row];
    }
    x
}

fn radau_tables() -> &'static RadauTables {
    static TABLES: OnceLock<RadauTables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let h = compute_radau_nodes();

        // Quadrature weights via exact Vandermonde system: sum_j w[j] * h[j]^p = 1/(p+1).
        let mut vand = [[0.0; 8]; 8];
        let mut rhs = [0.0; 8];
        for p in 0_usize..8 {
            let p_i32 = i32::try_from(p).expect("0..8 fits in i32");
            let mut pow = 0.0_f64;
            for (j, hj) in h.iter().enumerate() {
                let val = if p == 0 { 1.0 } else { hj.powi(p_i32) };
                vand[p][j] = val;
                pow = 1.0 / (f64::from(p_i32) + 1.0);
            }
            rhs[p] = pow;
        }
        let w = solve_linear_8x8(vand, rhs);

        // Expansion matrix c: prod_{m=1..=j} (h - h[m]) = sum_{i=0..=j} c[j][i] * h^i.
        let mut c = [[0.0; 7]; 7];
        c[0][0] = 1.0;
        for j in 1..7 {
            let hj = h[j];
            c[j][0] = -hj * c[j - 1][0];
            for i in 1..j {
                c[j][i] = c[j - 1][i - 1] - hj * c[j - 1][i];
            }
            c[j][j] = 1.0;
        }

        let mut inv_diff = [[0.0; 8]; 8];
        for k in 0..8 {
            for m in 0..k {
                inv_diff[k][m] = 1.0 / (h[k] - h[m]);
            }
        }

        let mut h_pow = [[0.0; 7]; 8];
        for k in 1..8 {
            let mut acc = h[k];
            for entry in &mut h_pow[k] {
                *entry = acc;
                acc *= h[k];
            }
        }

        // Binomial coefficients C(k+1, m+1) for Taylor shift b_new[m] = q^(m+1) sum_k C(k+1, m+1) b_old[k].
        let mut raw_binom = [[0.0_f64; 8]; 8];
        for n in 0..8 {
            raw_binom[n][0] = 1.0;
            for k in 1..=n {
                raw_binom[n][k] = raw_binom[n - 1][k - 1] + raw_binom[n - 1][k];
            }
        }
        let mut shift_binom = [[0.0; 7]; 7];
        for k in 0..7 {
            for m in 0..=k {
                shift_binom[k][m] = raw_binom[k + 1][m + 1];
            }
        }

        RadauTables {
            h,
            w,
            c,
            inv_diff,
            h_pow,
            shift_binom,
        }
    })
}

/// Reusable state and scratch buffers for zero-allocation IAS15 integration.
#[derive(Clone, Debug)]
pub struct Ias15State {
    pub dt_recommended: f64,
    first_step: bool,
    dt_last: f64,
    n_bodies: usize,

    // Compensated summation remainders.
    csx: Vec<Vec3>,
    csv: Vec<Vec3>,
    cstau: Vec<f64>,

    // Polynomial coefficients `b`, divided differences `g`, and step-continuity corrections `e`.
    b: Vec<[Vec3; 7]>,
    g: Vec<[Vec3; 7]>,
    e: Vec<[Vec3; 7]>,
    b_last: Vec<[Vec3; 7]>,
    e_last: Vec<[Vec3; 7]>,

    // Scratch arrays reused on every iteration.
    masses: Vec<f64>,
    x0: Vec<Vec3>,
    v0: Vec<Vec3>,
    a0: Vec<Vec3>,
    dtau0: Vec<f64>,
    x_sub: Vec<Vec3>,
    dx_sub: Vec<Vec3>,
    v_sub: Vec<Vec3>,
    a_sub: Vec<Vec3>,
    dtau_sub: Vec<f64>,
    tau_rates: Vec<[f64; 8]>,
    workspace: ForceWorkspace,
}

impl Default for Ias15State {
    fn default() -> Self {
        Self::new()
    }
}

impl Ias15State {
    pub fn new() -> Self {
        Self {
            dt_recommended: 0.0,
            first_step: true,
            dt_last: 0.0,
            n_bodies: 0,
            csx: Vec::new(),
            csv: Vec::new(),
            cstau: Vec::new(),
            b: Vec::new(),
            g: Vec::new(),
            e: Vec::new(),
            b_last: Vec::new(),
            e_last: Vec::new(),
            masses: Vec::new(),
            x0: Vec::new(),
            v0: Vec::new(),
            a0: Vec::new(),
            dtau0: Vec::new(),
            x_sub: Vec::new(),
            dx_sub: Vec::new(),
            v_sub: Vec::new(),
            a_sub: Vec::new(),
            dtau_sub: Vec::new(),
            tau_rates: Vec::new(),
            workspace: ForceWorkspace::default(),
        }
    }

    /// Reset predictor state and compensated sums (call whenever bodies are added, removed, or merged).
    pub fn reset_buffers(&mut self, n: usize) {
        self.n_bodies = n;
        self.first_step = true;
        self.dt_last = 0.0;
        self.dt_recommended = 0.0;

        self.csx.clear();
        self.csx.resize(n, Vec3::ZERO);
        self.csv.clear();
        self.csv.resize(n, Vec3::ZERO);
        self.cstau.clear();
        self.cstau.resize(n, 0.0);

        let zero7 = [Vec3::ZERO; 7];
        self.b.clear();
        self.b.resize(n, zero7);
        self.g.clear();
        self.g.resize(n, zero7);
        self.e.clear();
        self.e.resize(n, zero7);
        self.b_last.clear();
        self.b_last.resize(n, zero7);
        self.e_last.clear();
        self.e_last.resize(n, zero7);

        self.masses.resize(n, 0.0);
        self.x0.resize(n, Vec3::ZERO);
        self.v0.resize(n, Vec3::ZERO);
        self.a0.resize(n, Vec3::ZERO);
        self.dtau0.resize(n, 1.0);
        self.x_sub.resize(n, Vec3::ZERO);
        self.dx_sub.resize(n, Vec3::ZERO);
        self.v_sub.resize(n, Vec3::ZERO);
        self.a_sub.resize(n, Vec3::ZERO);
        self.dtau_sub.resize(n, 1.0);
        self.tau_rates.resize(n, [1.0; 8]);
        self.workspace.ensure_len(n);
    }

    fn ensure_body_count(&mut self, n: usize) {
        if self.n_bodies != n {
            self.reset_buffers(n);
        }
    }

    /// Estimate a sensible initial timestep from pairwise orbital timescales.
    fn estimate_initial_dt(bodies: &[Body], config: &PhysicsConfig) -> f64 {
        let mut min_timescale = config.max_dt_days;
        let n = bodies.len();
        for i in 0..n {
            for j in (i + 1)..n {
                let m = bodies[i].mass + bodies[j].mass;
                if m <= 0.0 {
                    continue;
                }
                let r = bodies[i].position.distance(bodies[j].position);
                if r <= 0.0 {
                    continue;
                }
                let v = (bodies[i].velocity - bodies[j].velocity).norm();
                let t_freefall = (r * r * r / (crate::units::G * m)).sqrt();
                let t_cross = if v > 0.0 { r / v } else { f64::INFINITY };
                let t_pair = t_freefall.min(t_cross) * 0.05;
                if t_pair.is_finite() && t_pair > 0.0 {
                    min_timescale = min_timescale.min(t_pair);
                }
            }
        }
        min_timescale.clamp(config.min_dt_days, config.max_dt_days)
    }

    /// Refresh instantaneous `proper_time_rate` for all bodies (e.g., after creation or reset).
    pub fn refresh_rates(&mut self, bodies: &mut [Body], config: &PhysicsConfig) {
        let n = bodies.len();
        if n == 0 {
            return;
        }
        self.ensure_body_count(n);
        for (i, body) in bodies.iter().enumerate() {
            self.masses[i] = body.mass;
            self.x0[i] = body.position;
            self.v0[i] = body.velocity;
        }
        compute_accelerations(
            &self.masses,
            &self.x0,
            &self.v0,
            config,
            &mut self.workspace,
            &mut self.a0,
            &mut self.dtau0,
        );
        for (i, body) in bodies.iter_mut().enumerate() {
            body.proper_time_rate = self.dtau0[i];
        }
    }

    /// Advance the system by exactly `target_dt` Julian days (may be negative or zero).
    ///
    /// Preserves `dt_recommended` across remainder substeps for peak efficiency.
    pub fn step_exact(&mut self, bodies: &mut [Body], config: &PhysicsConfig, target_dt: f64) {
        let _ = self.step_exact_bounded(bodies, config, target_dt, usize::MAX);
    }

    /// Advance by up to `max_substeps` adaptive IAS15 substeps toward `target_dt`, returning
    /// the actual elapsed simulation time (matching `target_dt` sign).
    pub fn step_exact_bounded(
        &mut self,
        bodies: &mut [Body],
        config: &PhysicsConfig,
        target_dt: f64,
        max_substeps: usize,
    ) -> f64 {
        let n = bodies.len();
        if n == 0 || target_dt == 0.0 || max_substeps == 0 {
            if n > 0 {
                self.refresh_rates(bodies, config);
            }
            return 0.0;
        }
        self.ensure_body_count(n);

        let sign = target_dt.signum();
        let target_abs = target_dt.abs();
        let mut remaining = target_abs;
        let saved_initial = if self.dt_recommended > 0.0 {
            self.dt_recommended
        } else {
            Self::estimate_initial_dt(bodies, config)
        };
        let mut dt_next = saved_initial;
        let mut substeps = 0usize;

        while remaining > 0.0 {
            let mut is_final_remainder = false;
            let mut dt_try = dt_next.clamp(config.min_dt_days, config.max_dt_days);
            if dt_try >= remaining {
                dt_try = remaining;
                is_final_remainder = true;
            }
            let (dt_used, dt_suggested) = self.step_adaptive(bodies, config, sign * dt_try);
            let used_abs = dt_used.abs();
            remaining -= used_abs;
            if remaining <= 1e-15 * target_abs.max(1.0) {
                remaining = 0.0;
            }
            if !is_final_remainder {
                dt_next = dt_suggested.abs();
                self.dt_recommended = dt_next;
            } else if remaining == 0.0 && used_abs < dt_next * 0.5 {
                // Keep the healthy pre-remainder recommendation and avoid extrapolating
                // Taylor coefficients from a tiny leftover remainder slice on the next call.
                self.first_step = true;
            } else {
                dt_next = dt_suggested.abs();
                self.dt_recommended = dt_next;
            }
            substeps += 1;
            if substeps >= max_substeps {
                break;
            }
        }
        sign * (target_abs - remaining.max(0.0))
    }

    /// Advance by up to `max_substeps` adaptive IAS15 substeps toward `target_dt`, invoking
    /// `on_substep` after every accepted substep so collisions, mergers, and Roche disruptions
    /// never tunnel between frame boundaries.
    pub fn step_exact_bounded_with_hook<F>(
        &mut self,
        bodies: &mut Vec<Body>,
        config: &PhysicsConfig,
        target_dt: f64,
        max_substeps: usize,
        on_substep: F,
    ) -> f64
    where
        F: FnMut(&mut Vec<Body>) -> bool,
    {
        self.step_exact_budgeted_with_hook(
            bodies,
            config,
            target_dt,
            max_substeps,
            None,
            on_substep,
        )
        .0
    }

    /// Advance toward `target_dt` bounded by both `max_substeps` and an optional wall-clock
    /// microsecond budget (`max_wall_us`, enforced on non-WASM targets), returning
    /// `(actual_dt, substeps_used)`.
    pub fn step_exact_budgeted_with_hook<F>(
        &mut self,
        bodies: &mut Vec<Body>,
        config: &PhysicsConfig,
        target_dt: f64,
        max_substeps: usize,
        max_wall_us: Option<u64>,
        mut on_substep: F,
    ) -> (f64, usize)
    where
        F: FnMut(&mut Vec<Body>) -> bool,
    {
        let n = bodies.len();
        if n == 0 || target_dt == 0.0 || max_substeps == 0 {
            if n > 0 {
                self.refresh_rates(bodies, config);
            }
            return (0.0, 0);
        }
        self.ensure_body_count(n);

        #[cfg(not(target_arch = "wasm32"))]
        let deadline = max_wall_us.map(|us| (std::time::Instant::now(), u128::from(us)));
        #[cfg(target_arch = "wasm32")]
        let _ = max_wall_us;

        let sign = target_dt.signum();
        let target_abs = target_dt.abs();
        let mut remaining = target_abs;
        let saved_initial = if self.dt_recommended > 0.0 {
            self.dt_recommended
        } else {
            Self::estimate_initial_dt(bodies, config)
        };
        let mut dt_next = saved_initial;
        let mut substeps = 0usize;

        while remaining > 0.0 {
            let mut is_final_remainder = false;
            let mut dt_try = dt_next.clamp(config.min_dt_days, config.max_dt_days);
            if dt_try >= remaining {
                dt_try = remaining;
                is_final_remainder = true;
            }
            let (dt_used, dt_suggested) = self.step_adaptive(bodies, config, sign * dt_try);
            let used_abs = dt_used.abs();
            remaining -= used_abs;
            if remaining <= 1e-15 * target_abs.max(1.0) {
                remaining = 0.0;
            }
            if !is_final_remainder || (remaining != 0.0 && used_abs >= dt_try * 0.5) {
                dt_next = dt_suggested.abs();
                self.dt_recommended = dt_next;
            } else if used_abs < dt_next * 0.5 {
                self.first_step = true;
            }

            if on_substep(bodies) {
                self.reset_buffers(bodies.len());
                if bodies.is_empty() {
                    substeps += 1;
                    break;
                }
                self.refresh_rates(bodies, config);
                dt_next = Self::estimate_initial_dt(bodies, config);
                self.dt_recommended = dt_next;
            }

            substeps += 1;
            if substeps >= max_substeps {
                break;
            }
            #[cfg(not(target_arch = "wasm32"))]
            if substeps >= 2 {
                if let Some((start, budget_us)) = deadline {
                    if start.elapsed().as_micros() >= budget_us {
                        break;
                    }
                }
            }
        }
        (sign * (target_abs - remaining.max(0.0)), substeps)
    }

    /// Advance by a single adaptive IAS15 substep, returning `(dt_used, dt_next_suggested)`.
    fn step_adaptive(
        &mut self,
        bodies: &mut [Body],
        config: &PhysicsConfig,
        mut dt: f64,
    ) -> (f64, f64) {
        let tables = radau_tables();
        let n = bodies.len();
        let sign = dt.signum();

        for (i, body) in bodies.iter().enumerate() {
            self.masses[i] = body.mass;
            self.x0[i] = body.position;
            self.v0[i] = body.velocity;
        }

        compute_accelerations(
            &self.masses,
            &self.x0,
            &self.v0,
            config,
            &mut self.workspace,
            &mut self.a0,
            &mut self.dtau0,
        );
        for i in 0..n {
            self.tau_rates[i][0] = self.dtau0[i];
        }

        let mut prev_err_ratio = f64::INFINITY;
        for retry in 0..MAX_STEP_RETRIES {
            self.predict_b_and_g(n, dt, tables);

            let dt2 = dt * dt;
            // Fixed-point predictor-corrector iteration across all 7 implicit Gauss-Radau nodes.
            let mut prev_max_delta_b6 = f64::INFINITY;
            for iter in 0..MAX_ITERATIONS {
                let mut max_delta_b6 = 0.0_f64;
                let mut max_acc = 0.0_f64;

                for k in 1..8 {
                    let h = tables.h[k];
                    let hp = &tables.h_pow[k];
                    let dt_h = dt * h;
                    let dt2_h2_half = 0.5 * dt2 * hp[1];

                    for i in 0..n {
                        let bi = &self.b[i];
                        let a0i = self.a0[i];
                        // Position polynomial at h_k.
                        let x_poly = (bi[0] * (hp[2] / 6.0))
                            + (bi[1] * (hp[3] / 12.0))
                            + (bi[2] * (hp[4] / 20.0))
                            + (bi[3] * (hp[5] / 30.0))
                            + (bi[4] * (hp[6] / 42.0))
                            + (bi[5] * (hp[6] * h / 56.0))
                            + (bi[6] * (hp[6] * h * h / 72.0));
                        // Velocity polynomial at h_k.
                        let v_poly = (bi[0] * (hp[1] / 2.0))
                            + (bi[1] * (hp[2] / 3.0))
                            + (bi[2] * (hp[3] / 4.0))
                            + (bi[3] * (hp[4] / 5.0))
                            + (bi[4] * (hp[5] / 6.0))
                            + (bi[5] * (hp[6] / 7.0))
                            + (bi[6] * (hp[6] * h / 8.0));

                        let dx = self.v0[i] * dt_h + a0i * dt2_h2_half + x_poly * dt2;
                        self.dx_sub[i] = dx;
                        self.x_sub[i] = self.x0[i] + dx;
                        self.v_sub[i] = self.v0[i] + a0i * dt_h + v_poly * dt;
                    }

                    compute_accelerations_with_offsets(
                        &self.masses,
                        &self.x0,
                        &self.csx,
                        &self.dx_sub,
                        &self.v_sub,
                        config,
                        &mut self.workspace,
                        &mut self.a_sub,
                        &mut self.dtau_sub,
                    );

                    let inv_hk = 1.0 / h;
                    let inv_diff_k = &tables.inv_diff[k];
                    for i in 0..n {
                        self.tau_rates[i][k] = self.dtau_sub[i];

                        // Update divided difference g[i][k-1].
                        let mut q = (self.a_sub[i] - self.a0[i]) * inv_hk;
                        for m in 0..(k - 1) {
                            q = (q - self.g[i][m]) * inv_diff_k[m + 1];
                        }
                        let old_g = self.g[i][k - 1];
                        let delta_g = q - old_g;
                        self.g[i][k - 1] = q;

                        // Incrementally propagate delta_g into power-series coefficients b[i].
                        let col = &tables.c[k - 1];
                        for m in 0..k {
                            self.b[i][m] += delta_g * col[m];
                        }

                        if k == 7 {
                            let db = delta_g.norm();
                            if db > max_delta_b6 {
                                max_delta_b6 = db;
                            }
                            let a_norm = self.a_sub[i].norm();
                            if a_norm > max_acc {
                                max_acc = a_norm;
                            }
                        }
                    }
                }

                if max_acc == 0.0
                    || max_delta_b6 <= CONVERGENCE_TOL * max_acc
                    || (iter >= 2
                        && max_delta_b6 >= prev_max_delta_b6
                        && max_delta_b6 <= 1e-12 * max_acc)
                {
                    break;
                }
                prev_max_delta_b6 = max_delta_b6;
            }

            // Rein & Spiegel (2015) Eq. 12: normalize max |b6| by global max |a|
            // so low-acceleration bodies (e.g. Sun in Sun-Earth-Moon or Lagrange points)
            // do not amplify floating-point roundoff when dt shrinks.
            let mut max_a = 0.0_f64;
            let mut max_b6 = 0.0_f64;
            for i in 0..n {
                let a_norm = self.a_sub[i].norm().max(self.a0[i].norm());
                if a_norm > max_a {
                    max_a = a_norm;
                }
                let b6_norm = self.b[i][6].norm();
                if b6_norm > max_b6 {
                    max_b6 = b6_norm;
                }
            }
            let err_ratio = if max_a > 0.0 { max_b6 / max_a } else { 0.0 };

            let tol = config.ias15_tolerance.max(1e-15);
            let mut dt_new_abs = if err_ratio.is_finite() && err_ratio > 0.0 {
                dt.abs() * (tol / err_ratio).powf(1.0 / 7.0)
            } else if err_ratio.is_finite() {
                dt.abs() * MAX_STEP_GROWTH
            } else {
                dt.abs() * MIN_STEP_SHRINK
            };

            let at_min_step = dt.abs() <= config.min_dt_days * (1.0 + 1e-12);
            let roundoff_stalled = retry >= 1
                && err_ratio.is_finite()
                && err_ratio < 1e-4
                && err_ratio >= prev_err_ratio * 0.5;
            let accept = err_ratio.is_finite()
                && (err_ratio <= tol / SAFETY_FACTOR || at_min_step || roundoff_stalled);

            if accept {
                if roundoff_stalled {
                    dt_new_abs = dt_new_abs.max(dt.abs());
                }
                // Commit position, velocity, and proper time with compensated summation.
                for (i, body) in bodies.iter_mut().enumerate() {
                    let bi = &self.b[i];
                    let a0i = self.a0[i];

                    let dx_poly = bi[0] * (1.0 / 6.0)
                        + bi[1] * (1.0 / 12.0)
                        + bi[2] * (1.0 / 20.0)
                        + bi[3] * (1.0 / 30.0)
                        + bi[4] * (1.0 / 42.0)
                        + bi[5] * (1.0 / 56.0)
                        + bi[6] * (1.0 / 72.0);
                    let dv_poly = bi[0] * (1.0 / 2.0)
                        + bi[1] * (1.0 / 3.0)
                        + bi[2] * (1.0 / 4.0)
                        + bi[3] * (1.0 / 5.0)
                        + bi[4] * (1.0 / 6.0)
                        + bi[5] * (1.0 / 7.0)
                        + bi[6] * (1.0 / 8.0);

                    let dx = self.v0[i] * dt + a0i * (0.5 * dt2) + dx_poly * dt2;
                    let dv = a0i * dt + dv_poly * dt;

                    let mut dtau = 0.0;
                    for (j, wj) in tables.w.iter().enumerate() {
                        dtau += wj * self.tau_rates[i][j];
                    }
                    dtau *= dt;

                    compensated_add_vec3(&mut body.position, &mut self.csx[i], dx);
                    compensated_add_vec3(&mut body.velocity, &mut self.csv[i], dv);
                    compensated_add(&mut body.proper_time, &mut self.cstau[i], dtau);
                    body.proper_time_rate = self.dtau0[i];
                }

                // Store predictor state for the next step.
                for i in 0..n {
                    for m in 0..7 {
                        self.b_last[i][m] = self.b[i][m];
                        self.e_last[i][m] = self.e[i][m];
                    }
                }
                self.dt_last = dt;
                self.first_step = false;

                dt_new_abs = dt_new_abs
                    .min(dt.abs() * MAX_STEP_GROWTH)
                    .max(dt.abs() * MIN_STEP_SHRINK)
                    .clamp(config.min_dt_days, config.max_dt_days);
                return (dt, sign * dt_new_abs);
            }

            // Reject step and shrink smoothly.
            prev_err_ratio = err_ratio;
            let factor = if err_ratio.is_finite() && err_ratio > 0.0 {
                (0.5 * (tol / err_ratio).powf(1.0 / 7.0)).clamp(MIN_STEP_SHRINK, 0.5)
            } else {
                MIN_STEP_SHRINK
            };
            let shrunk = (dt.abs() * factor).max(config.min_dt_days);
            dt = sign * shrunk;
        }

        // Fallback commit at minimum step if retries exhausted (extreme singularity encounter).
        self.commit_euler_guard(bodies, dt);
        (dt, sign * config.min_dt_days)
    }

    fn predict_b_and_g(&mut self, n: usize, dt: f64, tables: &RadauTables) {
        if self.first_step || self.dt_last == 0.0 {
            let zero7 = [Vec3::ZERO; 7];
            for i in 0..n {
                self.b[i] = zero7;
                self.g[i] = zero7;
                self.e[i] = zero7;
            }
            return;
        }

        let q = dt / self.dt_last;
        // Never extrapolate a 7th-degree polynomial across huge step-size jumps (q^7 overflows/amplifies noise).
        if !q.is_finite() || q.abs() > 10.0 || q.abs() < 1e-3 {
            let zero7 = [Vec3::ZERO; 7];
            for i in 0..n {
                self.b[i] = zero7;
                self.g[i] = zero7;
                self.e[i] = zero7;
            }
            return;
        }
        let mut q_pow = [0.0; 7];
        q_pow[0] = q;
        for m in 1..7 {
            q_pow[m] = q_pow[m - 1] * q;
        }

        for i in 0..n {
            let bl = &self.b_last[i];
            let mut e_new = [Vec3::ZERO; 7];
            for m in 0..7 {
                let mut sum = Vec3::ZERO;
                for k in m..7 {
                    sum += bl[k] * tables.shift_binom[k][m];
                }
                e_new[m] = sum * q_pow[m];
            }
            self.e[i] = e_new;
            self.b[i] = e_new;

            // Recompute divided differences g consistent with predicted b via backward substitution.
            let mut g_pred = [Vec3::ZERO; 7];
            for j in (0..7).rev() {
                let mut val = self.b[i][j];
                for k in (j + 1)..7 {
                    val -= tables.c[k][j] * g_pred[k];
                }
                g_pred[j] = val;
            }
            self.g[i] = g_pred;
        }
    }

    fn commit_euler_guard(&mut self, bodies: &mut [Body], dt: f64) {
        let dt2 = 0.5 * dt * dt;
        for (i, body) in bodies.iter_mut().enumerate() {
            compensated_add_vec3(
                &mut body.position,
                &mut self.csx[i],
                self.v0[i] * dt + self.a0[i] * dt2,
            );
            compensated_add_vec3(&mut body.velocity, &mut self.csv[i], self.a0[i] * dt);
            compensated_add(
                &mut body.proper_time,
                &mut self.cstau[i],
                self.dtau0[i] * dt,
            );
            body.proper_time_rate = self.dtau0[i];
        }
        self.first_step = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radau_quadrature_integrates_polynomials_to_degree_14() {
        let tables = radau_tables();
        for deg in 0..=14 {
            let approx: f64 = tables
                .h
                .iter()
                .zip(tables.w.iter())
                .map(|(h, w)| w * h.powi(deg))
                .sum();
            let exact = 1.0 / (f64::from(deg) + 1.0);
            assert!(
                (approx - exact).abs() < 1e-14,
                "Degree {deg}: approx={approx}, exact={exact}"
            );
        }
    }

    #[test]
    fn radau_c_matrix_inverts_divided_differences() {
        let tables = radau_tables();
        let g = [1.3, -0.7, 2.1, -0.4, 0.9, -1.2, 0.5];
        let mut b = [0.0; 7];
        for (i, bi) in b.iter_mut().enumerate() {
            let mut sum = 0.0;
            for j in i..7 {
                sum += tables.c[j][i] * g[j];
            }
            *bi = sum;
        }
        let mut g_rec = [0.0; 7];
        for j in (0..7).rev() {
            let mut val = b[j];
            for k in (j + 1)..7 {
                val -= tables.c[k][j] * g_rec[k];
            }
            g_rec[j] = val;
        }
        for (orig, rec) in g.iter().zip(g_rec.iter()) {
            assert!((orig - rec).abs() < 1e-14);
        }
    }
}
