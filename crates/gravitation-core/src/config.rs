use crate::units::C_AU_PER_DAY;

/// Active gravitational theory / post-Newtonian approximation order.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RelativityMode {
    /// Exact Newtonian pairwise gravitation (`1 / r^2`).
    NewtonianOnly,
    /// Newton + 1PN Einstein-Infeld-Hoffmann (EIH) equations of motion.
    PostNewtonian1PN,
    /// Newton + 1PN EIH + 2.5PN Damour-Deruelle gravitational radiation reaction.
    PostNewtonianFull,
}

/// Simulation physics and numerical integrator configuration.
#[derive(Clone, Debug)]
pub struct PhysicsConfig {
    pub relativity_mode: RelativityMode,
    /// Multiplier applied to the speed of light (`1.0` = true physical `c`).
    /// Lower values exaggerate relativistic effects for educational visualization.
    pub speed_of_light_scale: f64,
    pub enable_collisions: bool,
    pub enable_roche_disruption: bool,
    /// Target fractional truncation error tolerance for IAS15 (`eps_b`).
    pub ias15_tolerance: f64,
    pub min_dt_days: f64,
    pub max_dt_days: f64,
}

impl Default for PhysicsConfig {
    fn default() -> Self {
        Self {
            relativity_mode: RelativityMode::PostNewtonianFull,
            speed_of_light_scale: 1.0,
            enable_collisions: true,
            enable_roche_disruption: true,
            ias15_tolerance: 1e-9,
            min_dt_days: 1e-10,
            max_dt_days: 10.0,
        }
    }
}

impl PhysicsConfig {
    /// Effective speed of light in `AU / day`.
    #[inline]
    pub fn effective_c(&self) -> f64 {
        C_AU_PER_DAY * self.speed_of_light_scale.max(1e-6)
    }
}
