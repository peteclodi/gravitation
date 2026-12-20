use crate::body::{Body, BodyKind};
use crate::config::PhysicsConfig;
use crate::units::{
    km_to_au, schwarzschild_radius_au, AU_METERS, CMB_TEMP_K, SOLAR_LUMINOSITY_W, SOLAR_MASS_KG,
    SOLAR_RADIUS_AU, STEFAN_BOLTZMANN_SI,
};
use crate::vec3::Vec3;

/// Discrete astrophysical event emitted during a simulation step.
#[derive(Clone, Debug, PartialEq)]
pub enum SimEvent {
    Merger {
        survivor_id: u64,
        absorbed_id: u64,
        position: Vec3,
        impact_energy: f64,
        ejecta_mass: f64,
    },
    RocheDisruption {
        primary_id: u64,
        disrupted_id: u64,
        position: Vec3,
        velocity: Vec3,
        mass: f64,
        roche_radius_au: f64,
    },
    StellarEvolution {
        body_id: u64,
        from_kind: BodyKind,
        to_kind: BodyKind,
        position: Vec3,
        mass_solar: f64,
        is_supernova: bool,
    },
}

/// Evaluate astrophysical evolution thresholds after a merger (Planet -> Red Dwarf -> Sun ->
/// Blue Giant -> Supernova -> Magnetar / Black Hole at Chandrasekhar & TOV mass limits).
fn maybe_evolve_body(body: &mut Body, c: f64) -> Option<(BodyKind, BodyKind, bool)> {
    let from = body.kind;
    let m = body.mass;

    let (to_kind, is_supernova) = match from {
        BodyKind::Earth
        | BodyKind::Jupiter
        | BodyKind::Saturn
        | BodyKind::Moon
        | BodyKind::Mercury
        | BodyKind::Venus
        | BodyKind::Mars
        | BodyKind::Uranus
        | BodyKind::Neptune
        | BodyKind::Custom
            if m >= 0.08 =>
        {
            (BodyKind::RedDwarf, false)
        }
        BodyKind::RedDwarf if m >= 0.6 => (BodyKind::Sun, false),
        BodyKind::Sun if m >= 4.5 => (BodyKind::BlueGiant, false),
        BodyKind::WhiteDwarf if m >= 2.5 => (BodyKind::BlackHole, true),
        BodyKind::WhiteDwarf if m >= 1.44 => (BodyKind::Magnetar, true),
        BodyKind::NeutronStar | BodyKind::Pulsar | BodyKind::Magnetar if m >= 2.5 => {
            (BodyKind::BlackHole, true)
        }
        BodyKind::BlueGiant if m >= 20.0 => (BodyKind::BlackHole, true),
        _ => return None,
    };

    body.kind = to_kind;
    body.name = to_kind.default_name().to_string();
    match to_kind {
        BodyKind::RedDwarf => {
            body.luminosity_solar = 0.008;
            body.effective_temp_k = 3_100.0;
            body.radius = (0.27 * SOLAR_RADIUS_AU).max(body.radius);
            body.is_fluid = true;
        }
        BodyKind::Sun => {
            body.luminosity_solar = m.powf(3.5).clamp(0.2, 40.0);
            body.effective_temp_k = 5_778.0;
            body.is_fluid = true;
        }
        BodyKind::BlueGiant => {
            body.luminosity_solar = (m.powf(3.0) * 10.0).min(50_000.0);
            body.effective_temp_k = 24_000.0;
            body.is_fluid = true;
        }
        BodyKind::Magnetar => {
            body.radius = km_to_au(12.0);
            body.luminosity_solar = 0.004;
            body.effective_temp_k = 1_200_000.0;
            body.spin_period_days = 0.000_07;
            body.magnetic_tilt_rad = 0.55;
            body.is_fluid = false;
        }
        BodyKind::BlackHole => {
            body.radius = schwarzschild_radius_au(m, c);
            body.luminosity_solar = 0.0;
            body.effective_temp_k = 0.0;
            body.spin_period_days = 0.0;
            body.is_fluid = false;
        }
        _ => {}
    }
    Some((from, to_kind, is_supernova))
}

/// Compute the tidal disruption (Roche) limit distance in AU between a massive primary
/// and a less-massive non-stellar, non-compact satellite.
pub fn compute_roche_limit_au(primary: &Body, satellite: &Body) -> Option<f64> {
    if satellite.mass <= 0.0
        || satellite.mass >= primary.mass
        || satellite.is_compact()
        || satellite.is_star()
        || satellite.kind == BodyKind::AtomicClockProbe
    {
        return None;
    }
    let factor = if satellite.is_fluid { 2.44 } else { 1.26 };
    let mass_ratio = primary.mass / satellite.mass;
    Some(factor * satellite.radius * mass_ratio.cbrt())
}

/// Compute the effective tidal capture/accretion radius when a Black Hole encounters
/// a less massive star, planet, or moon. Stars crossing `r_t` are tidally captured and
/// accreted; planets/moons crossing `0.55 * r_t` plunge in and merge directly while
/// grazing encounters in `0.55..1.0 * r_Roche` still form Roche debris rings.
fn black_hole_tidal_capture_radius(bh: &Body, victim: &Body, c: f64) -> Option<f64> {
    if bh.kind != BodyKind::BlackHole
        || victim.kind == BodyKind::BlackHole
        || victim.mass <= 0.0
        || victim.radius <= 0.0
        || victim.mass >= bh.mass
    {
        return None;
    }
    let r_t = 1.5 * victim.radius * (bh.mass / victim.mass).cbrt();
    let capture = if victim.is_star() { r_t } else { 0.55 * r_t };
    Some(capture.max(bh.effective_capture_radius(c)))
}

/// Resolve physical contact mergers and Roche-limit tidal disruptions.
/// Returns `true` if `bodies` was mutated (requiring an integrator buffer reset).
pub fn resolve_interactions(
    bodies: &mut Vec<Body>,
    config: &PhysicsConfig,
    events: &mut Vec<SimEvent>,
) -> bool {
    let mut mutated = false;
    let c = config.effective_c();

    // Resolve collisions / mergers until no overlapping pairs remain.
    if config.enable_collisions {
        'merge_loop: loop {
            let n = bodies.len();
            for i in 0..n {
                for j in (i + 1)..n {
                    let r = bodies[i].position.distance(bodies[j].position);
                    let bh_capture = black_hole_tidal_capture_radius(&bodies[i], &bodies[j], c)
                        .or_else(|| black_hole_tidal_capture_radius(&bodies[j], &bodies[i], c))
                        .unwrap_or(0.0);
                    let r_hit = (bodies[i].effective_capture_radius(c)
                        + bodies[j].effective_capture_radius(c))
                    .max(bh_capture);
                    if r <= r_hit {
                        let mass_equal = (bodies[j].mass - bodies[i].mass).abs()
                            <= 1e-15 * bodies[i].mass.max(bodies[j].mass).max(1.0);
                        let (survivor_idx, absorbed_idx) = if bodies[j].mass > bodies[i].mass
                            || (mass_equal && bodies[j].id < bodies[i].id)
                        {
                            (j, i)
                        } else {
                            (i, j)
                        };

                        let survivor = bodies[survivor_idx].clone();
                        let absorbed = bodies[absorbed_idx].clone();

                        let m1 = survivor.mass;
                        let m2 = absorbed.mass;
                        let m_tot = m1 + m2;
                        let rel_v = survivor.velocity - absorbed.velocity;

                        let (new_pos, new_vel, impact_energy) = if m_tot > 0.0 {
                            let pos = (survivor.position * m1 + absorbed.position * m2) / m_tot;
                            let vel = (survivor.velocity * m1 + absorbed.velocity * m2) / m_tot;
                            let mu = (m1 * m2) / m_tot;
                            (pos, vel, 0.5 * mu * rel_v.norm_sq())
                        } else {
                            (survivor.position, survivor.velocity, 0.0)
                        };

                        let new_radius = if survivor.kind == BodyKind::BlackHole {
                            schwarzschild_radius_au(m_tot, c)
                        } else {
                            (survivor.radius.powi(3) + absorbed.radius.powi(3)).cbrt()
                        };

                        // Estimate thermal heating from inelastic impact kinetic energy.
                        let energy_joules = impact_energy
                            * SOLAR_MASS_KG
                            * (AU_METERS / crate::units::DAY_SECONDS).powi(2);
                        let mass_kg = (m_tot * SOLAR_MASS_KG).max(1.0);
                        let delta_t = (energy_joules / (mass_kg * 1_000.0)).min(1e6);

                        let merged = &mut bodies[survivor_idx];
                        merged.mass = m_tot;
                        merged.position = new_pos;
                        merged.velocity = new_vel;
                        merged.radius = new_radius;
                        merged.effective_temp_k = (merged.effective_temp_k + delta_t).max(0.0);

                        events.push(SimEvent::Merger {
                            survivor_id: survivor.id,
                            absorbed_id: absorbed.id,
                            position: new_pos,
                            impact_energy,
                            ejecta_mass: m2 * 0.01,
                        });

                        if let Some((from_kind, to_kind, is_supernova)) =
                            maybe_evolve_body(merged, c)
                        {
                            events.push(SimEvent::StellarEvolution {
                                body_id: merged.id,
                                from_kind,
                                to_kind,
                                position: merged.position,
                                mass_solar: merged.mass,
                                is_supernova,
                            });
                        }

                        bodies.remove(absorbed_idx);
                        mutated = true;
                        continue 'merge_loop;
                    }
                }
            }
            break;
        }
    }

    // Resolve Roche-limit tidal disruptions.
    if config.enable_roche_disruption {
        let mut to_remove: Vec<usize> = Vec::new();
        let n = bodies.len();
        for i in 0..n {
            for j in 0..n {
                if i == j || to_remove.contains(&j) {
                    continue;
                }
                if let Some(roche_r) = compute_roche_limit_au(&bodies[i], &bodies[j]) {
                    let dist = bodies[i].position.distance(bodies[j].position);
                    if dist < roche_r {
                        events.push(SimEvent::RocheDisruption {
                            primary_id: bodies[i].id,
                            disrupted_id: bodies[j].id,
                            position: bodies[j].position,
                            velocity: bodies[j].velocity,
                            mass: bodies[j].mass,
                            roche_radius_au: roche_r,
                        });
                        to_remove.push(j);
                    }
                }
            }
        }
        if !to_remove.is_empty() {
            to_remove.sort_unstable();
            to_remove.dedup();
            for idx in to_remove.into_iter().rev() {
                bodies.remove(idx);
            }
            mutated = true;
        }
    }

    mutated
}

/// Update equilibrium radiative surface temperatures of non-stellar, non-compact bodies
/// from the inverse-square bolometric flux of all luminous bodies using Stefan-Boltzmann.
pub fn update_radiative_temperatures(bodies: &mut [Body]) {
    let four_pi = 4.0 * std::f64::consts::PI;
    let four_sigma = 4.0 * STEFAN_BOLTZMANN_SI;

    let sources: Vec<(Vec3, f64)> = bodies
        .iter()
        .filter(|b| b.luminosity_solar > 0.0)
        .map(|b| (b.position, b.luminosity_solar * SOLAR_LUMINOSITY_W))
        .collect();

    for body in bodies.iter_mut() {
        if body.is_star() || body.is_compact() {
            continue;
        }
        let mut total_flux = 0.0;
        for (src_pos, src_lum_w) in &sources {
            let d_m = body.position.distance(*src_pos) * AU_METERS;
            if d_m > 0.0 {
                total_flux += src_lum_w / (four_pi * d_m * d_m);
            }
        }
        let t_eq = ((1.0 - body.albedo.clamp(0.0, 1.0)) * total_flux / four_sigma).powf(0.25);
        body.effective_temp_k = (t_eq * body.greenhouse_factor).max(CMB_TEMP_K);
    }
}
