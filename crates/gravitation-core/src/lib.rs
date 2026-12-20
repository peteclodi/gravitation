//! Pure Rust `f64` N-body Newtonian and Post-Newtonian General Relativity physics core.
//!
//! Designed to run natively on desktop and compiled to WebAssembly SIMD for browsers,
//! Chromebooks, iPads, and Android/Fire HD tablets with zero external dependencies.

pub mod barnes_hut;
pub mod body;
pub mod config;
pub mod diagnostics;
pub mod ephemeris;
pub mod forces;
pub mod ias15;
pub mod orbit;
pub mod presets;
pub mod roche;
pub mod simulation;
pub mod units;
pub mod vec3;

pub use barnes_hut::BarnesHutTree;
pub use body::{Body, BodyKind};
pub use config::{PhysicsConfig, RelativityMode};
pub use diagnostics::{
    compute_diagnostics, gravitational_potential_at, quadrupole_strain_components,
    SystemDiagnostics,
};
pub use ephemeris::{
    build_solar_system_at_julian_date, unix_secs_to_julian_date, J2000_JD, UNIX_EPOCH_JD,
};
pub use forces::{compute_accelerations, ForceWorkspace};
pub use ias15::Ias15State;
pub use orbit::{
    analyze_orbital_elements, apply_circular_orbit_magnet, compute_auto_orbit_velocity,
    compute_hill_radius_au, find_dominant_parent, predict_orbit_preview, AutoOrbitSolution,
    OrbitClassification, OrbitPreview, OrbitalElements,
};
pub use presets::{build_scenario, zero_barycenter_momentum, ScenarioKind};
pub use roche::{
    compute_roche_limit_au, resolve_interactions, update_radiative_temperatures, SimEvent,
};
pub use simulation::Simulation;
pub use vec3::Vec3;
