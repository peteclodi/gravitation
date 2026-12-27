use crate::body::{Body, BodyKind};
use crate::config::PhysicsConfig;
use crate::diagnostics::{compute_diagnostics, SystemDiagnostics};
use crate::ias15::Ias15State;
use crate::orbit::{
    compute_auto_orbit_velocity, predict_orbit_preview, AutoOrbitSolution, OrbitPreview,
};
use crate::presets::{build_scenario, zero_barycenter_momentum, ScenarioKind};
use crate::roche::{resolve_interactions, update_radiative_temperatures, SimEvent};
use crate::vec3::Vec3;

/// High-level simulation controller combining the body roster, IAS15 solver,
/// astrophysical event handling, and placement helpers.
#[derive(Clone, Debug)]
pub struct Simulation {
    bodies: Vec<Body>,
    config: PhysicsConfig,
    time_days: f64,
    ias15: Ias15State,
    events: Vec<SimEvent>,
    initial_energy: Option<f64>,
    next_id: u64,
    last_substeps: usize,
}

impl Simulation {
    pub fn new(config: PhysicsConfig) -> Self {
        Self {
            bodies: Vec::new(),
            config,
            time_days: 0.0,
            ias15: Ias15State::new(),
            events: Vec::new(),
            initial_energy: None,
            next_id: 1,
            last_substeps: 0,
        }
    }

    pub fn from_scenario(kind: ScenarioKind, config: PhysicsConfig) -> Self {
        Self::from_bodies(build_scenario(kind), config)
    }

    pub fn from_bodies(bodies: Vec<Body>, config: PhysicsConfig) -> Self {
        let max_id = bodies.iter().map(|b| b.id).max().unwrap_or(0);
        let mut sim = Self {
            bodies,
            config,
            time_days: 0.0,
            ias15: Ias15State::new(),
            events: Vec::new(),
            initial_energy: None,
            next_id: max_id + 1,
            last_substeps: 0,
        };
        sim.sync_after_mutation();
        sim
    }

    fn sync_after_mutation(&mut self) {
        update_radiative_temperatures(&mut self.bodies);
        self.ias15.reset_buffers(self.bodies.len());
        self.ias15.refresh_rates(&mut self.bodies, &self.config);
        let diag = compute_diagnostics(&self.bodies, self.time_days, None);
        self.initial_energy = Some(diag.total_energy);
    }

    pub fn bodies(&self) -> &[Body] {
        &self.bodies
    }

    pub fn bodies_mut(&mut self) -> &mut [Body] {
        &mut self.bodies
    }

    pub fn config(&self) -> &PhysicsConfig {
        &self.config
    }

    pub fn config_mut(&mut self) -> &mut PhysicsConfig {
        &mut self.config
    }

    pub fn time_days(&self) -> f64 {
        self.time_days
    }

    pub fn last_substeps(&self) -> usize {
        self.last_substeps
    }

    pub fn add_body(&mut self, mut body: Body) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        body.id = id;
        self.bodies.push(body);
        self.sync_after_mutation();
        id
    }

    pub fn add_preset_body(&mut self, kind: BodyKind, position: Vec3, velocity: Vec3) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let body = Body::from_preset(id, kind, position, velocity);
        self.bodies.push(body);
        self.sync_after_mutation();
        id
    }

    /// Place a preset body into an exact circular orbit around its hierarchically detected parent.
    /// Optionally applies linear-momentum-conserving recoil to the parent body.
    pub fn add_body_auto_orbit(
        &mut self,
        kind: BodyKind,
        position: Vec3,
        retrograde: bool,
        orbital_normal: Vec3,
        balance_recoil: bool,
    ) -> (u64, Option<AutoOrbitSolution>) {
        let id = self.next_id;
        self.next_id += 1;
        let mut body = Body::from_preset(id, kind, position, Vec3::ZERO);
        let solution = compute_auto_orbit_velocity(
            &self.bodies,
            position,
            body.mass,
            retrograde,
            orbital_normal,
        );
        if let Some(ref sol) = solution {
            body.velocity = sol.velocity;
            if balance_recoil {
                self.bodies[sol.parent_index].velocity += sol.parent_recoil_delta_v;
            }
        }
        self.bodies.push(body);
        self.sync_after_mutation();
        (id, solution)
    }

    pub fn remove_body(&mut self, id: u64) -> bool {
        if let Some(idx) = self.bodies.iter().position(|b| b.id == id) {
            self.bodies.remove(idx);
            self.sync_after_mutation();
            true
        } else {
            false
        }
    }

    /// Move an existing body to a new position, optionally re-solving its circular
    /// auto-orbit velocity around the dominant remaining parent body.
    pub fn reposition_body(
        &mut self,
        id: u64,
        position: Vec3,
        auto_reorbit: bool,
        retrograde: bool,
        orbital_normal: Vec3,
    ) -> bool {
        let Some(idx) = self.bodies.iter().position(|b| b.id == id) else {
            return false;
        };
        let mass = self.bodies[idx].mass;
        self.bodies[idx].position = position;
        if auto_reorbit {
            let others: Vec<Body> = self
                .bodies
                .iter()
                .enumerate()
                .filter_map(|(i, b)| if i == idx { None } else { Some(b.clone()) })
                .collect();
            if let Some(sol) =
                compute_auto_orbit_velocity(&others, position, mass, retrograde, orbital_normal)
            {
                self.bodies[idx].velocity = sol.velocity;
            } else {
                self.bodies[idx].velocity = Vec3::ZERO;
            }
        } else {
            self.bodies[idx].velocity = Vec3::ZERO;
        }
        self.sync_after_mutation();
        true
    }

    pub fn zero_barycenter_momentum(&mut self) {
        zero_barycenter_momentum(&mut self.bodies);
        self.sync_after_mutation();
    }

    /// Advance simulation by `dt_days` Julian days, resolving mergers, Roche disruptions,
    /// and updating equilibrium radiative temperatures.
    pub fn step(&mut self, dt_days: f64) {
        let _ = self.step_bounded(dt_days, usize::MAX);
    }

    /// Advance simulation by up to `max_substeps` adaptive IAS15 substeps toward `dt_days`,
    /// returning the actual elapsed Julian days. Used by interactive runtimes to prevent stalls
    /// during grazing near-singular encounters.
    pub fn step_bounded(&mut self, dt_days: f64, max_substeps: usize) -> f64 {
        if self.bodies.is_empty() || dt_days == 0.0 {
            self.last_substeps = 0;
            return 0.0;
        }
        let events_ref = &mut self.events;
        let config_ref = &self.config;
        let (actual_dt, substeps) = self.ias15.step_exact_budgeted_with_hook(
            &mut self.bodies,
            config_ref,
            dt_days,
            max_substeps,
            None,
            |bodies| resolve_interactions(bodies, config_ref, events_ref),
        );
        self.last_substeps = substeps;
        self.time_days += actual_dt;
        self.next_id = self
            .next_id
            .max(self.bodies.iter().map(|b| b.id).max().unwrap_or(0) + 1);
        update_radiative_temperatures(&mut self.bodies);
        actual_dt
    }

    /// Real-time budgeted step bounded by both `max_substeps` and a wall-clock microsecond cap
    /// so interactive frames never spiral into CPU freezes at high time warp.
    pub fn step_realtime(&mut self, dt_days: f64, max_substeps: usize, max_wall_us: u64) -> f64 {
        if self.bodies.is_empty() || dt_days == 0.0 {
            self.last_substeps = 0;
            return 0.0;
        }
        let events_ref = &mut self.events;
        let config_ref = &self.config;
        let (actual_dt, substeps) = self.ias15.step_exact_budgeted_with_hook(
            &mut self.bodies,
            config_ref,
            dt_days,
            max_substeps,
            Some(max_wall_us),
            |bodies| resolve_interactions(bodies, config_ref, events_ref),
        );
        self.last_substeps = substeps;
        self.time_days += actual_dt;
        self.next_id = self
            .next_id
            .max(self.bodies.iter().map(|b| b.id).max().unwrap_or(0) + 1);
        update_radiative_temperatures(&mut self.bodies);
        actual_dt
    }

    pub fn drain_events(&mut self) -> Vec<SimEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn diagnostics(&self) -> SystemDiagnostics {
        compute_diagnostics(&self.bodies, self.time_days, self.initial_energy)
    }

    pub fn predict_placement(
        &self,
        kind: BodyKind,
        position: Vec3,
        velocity: Vec3,
        num_samples: usize,
        horizon_days: Option<f64>,
        snapped_to_circular: bool,
    ) -> OrbitPreview {
        let ghost = Body::from_preset(u64::MAX, kind, position, velocity);
        predict_orbit_preview(
            &self.bodies,
            &self.config,
            &ghost,
            num_samples,
            horizon_days,
            snapped_to_circular,
        )
    }
}
