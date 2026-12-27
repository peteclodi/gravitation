use crate::body::{Body, BodyKind};
use crate::config::PhysicsConfig;
use crate::units::{
    km_to_au, schwarzschild_radius_au, AU_METERS, CMB_TEMP_K, G, SOLAR_LUMINOSITY_W, SOLAR_MASS_KG,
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
        BodyKind::Nebula if m >= 0.08 => (BodyKind::Protostar, false),
        BodyKind::Protostar | BodyKind::Sun if m >= 4.5 => (BodyKind::BlueGiant, false),
        BodyKind::Protostar | BodyKind::RedDwarf if m >= 0.6 => (BodyKind::Sun, false),
        BodyKind::Protostar if m >= 0.22 => (BodyKind::RedDwarf, false),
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
        BodyKind::Protostar => {
            body.radius = (1.6 * SOLAR_RADIUS_AU).max(body.radius.min(2.2 * SOLAR_RADIUS_AU));
            body.luminosity_solar = 0.35;
            body.effective_temp_k = 4_200.0;
            body.spin_period_days = 4.5;
            body.magnetic_tilt_rad = 0.35;
            body.is_fluid = true;
        }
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
        || satellite.is_nebula()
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
                        let delta_t = (energy_joules / (mass_kg * 1_000.0)).min(25_000.0);

                        let can_emit_remnants = bodies.len() < 40
                            && survivor.kind != BodyKind::BlackHole
                            && absorbed.kind != BodyKind::BlackHole
                            && !survivor.is_nebula()
                            && !absorbed.is_nebula();
                        let is_massive_stellar = can_emit_remnants && m1 >= 0.08 && m2 >= 0.05;
                        let is_massive_gas_giant = can_emit_remnants
                            && !is_massive_stellar
                            && m1 >= 2e-4
                            && m2 >= 2e-4
                            && !survivor.is_star()
                            && !survivor.is_compact()
                            && !absorbed.is_star()
                            && !absorbed.is_compact();

                        let ejecta_total = if is_massive_stellar {
                            (0.10 * m2).min(0.09 * m_tot)
                        } else if is_massive_gas_giant {
                            0.08 * m2
                        } else {
                            0.0
                        };
                        let remnant_mass = m_tot - ejecta_total;
                        let mut next_id = bodies.iter().map(|b| b.id).max().unwrap_or(0) + 1;

                        let merged = &mut bodies[survivor_idx];
                        merged.mass = remnant_mass;
                        merged.position = new_pos;
                        merged.velocity = new_vel;
                        merged.radius = new_radius;
                        merged.effective_temp_k = (merged.effective_temp_k + delta_t).max(0.0);

                        events.push(SimEvent::Merger {
                            survivor_id: survivor.id,
                            absorbed_id: absorbed.id,
                            position: new_pos,
                            impact_energy,
                            ejecta_mass: if ejecta_total > 0.0 {
                                ejecta_total
                            } else {
                                m2 * 0.01
                            },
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

                        let merged_radius = merged.radius;
                        let mut spawned: Vec<Body> = Vec::new();
                        if is_massive_stellar || is_massive_gas_giant {
                            let sep = survivor.position - absorbed.position;
                            let impact_axis = if sep.norm_sq() > 1e-18 {
                                sep.normalize_or_zero()
                            } else {
                                Vec3::UNIT_X
                            };
                            let perp_raw = Vec3::new(-impact_axis.y, impact_axis.x, 0.0);
                            let perp_axis = if perp_raw.norm_sq() > 1e-12 {
                                perp_raw.normalize_or_zero()
                            } else {
                                Vec3::UNIT_Y
                            };

                            if is_massive_stellar {
                                let r_safe =
                                    (merged_radius * 6.0).max(0.28 * m_tot.cbrt().max(0.5));
                                let r_neb = r_safe * 1.15;
                                let r_proto = r_safe * 1.45;
                                let m_neb = 0.25 * ejecta_total;
                                let m_proto = 0.25 * ejecta_total;
                                let neb_radius =
                                    (0.045 * m_tot.cbrt().clamp(0.5, 2.5)).clamp(0.03, 0.11);
                                let proto_radius =
                                    (1.4 * SOLAR_RADIUS_AU * (m_proto / 0.15).max(0.2).cbrt())
                                        .clamp(0.4 * SOLAR_RADIUS_AU, 2.2 * SOLAR_RADIUS_AU);
                                let v_circ_neb = (G * remnant_mass / r_neb).sqrt();
                                let v_circ_proto = (G * remnant_mass / r_proto).sqrt();
                                let v_neb_off = perp_axis * (0.75 * v_circ_neb)
                                    + impact_axis * (0.85 * v_circ_neb);
                                let v_proto_off = impact_axis * (0.35 * v_circ_proto)
                                    + perp_axis * (0.95 * v_circ_proto);

                                for sign in [1.0_f64, -1.0_f64] {
                                    let mut neb = Body::from_preset(
                                        next_id,
                                        BodyKind::Nebula,
                                        new_pos + perp_axis * (sign * r_neb),
                                        new_vel + v_neb_off * sign,
                                    );
                                    next_id += 1;
                                    neb.mass = m_neb;
                                    neb.radius = neb_radius;
                                    spawned.push(neb);
                                }
                                for sign in [1.0_f64, -1.0_f64] {
                                    let mut proto = Body::from_preset(
                                        next_id,
                                        BodyKind::Protostar,
                                        new_pos + impact_axis * (sign * r_proto),
                                        new_vel + v_proto_off * sign,
                                    );
                                    next_id += 1;
                                    proto.mass = m_proto;
                                    proto.radius = proto_radius;
                                    spawned.push(proto);
                                }
                            } else {
                                let r_safe = (merged_radius * 8.0).max(0.08);
                                let m_neb = 0.5 * ejecta_total;
                                let neb_radius = (0.025 * (m_tot / 1e-3).cbrt().clamp(0.6, 2.0))
                                    .clamp(0.015, 0.05);
                                let v_circ_neb = (G * remnant_mass / r_safe).sqrt();
                                let v_neb_off = perp_axis * (0.6 * v_circ_neb)
                                    + impact_axis * (0.9 * v_circ_neb);
                                for sign in [1.0_f64, -1.0_f64] {
                                    let mut neb = Body::from_preset(
                                        next_id,
                                        BodyKind::Nebula,
                                        new_pos + perp_axis * (sign * r_safe),
                                        new_vel + v_neb_off * sign,
                                    );
                                    next_id += 1;
                                    neb.mass = m_neb;
                                    neb.radius = neb_radius;
                                    spawned.push(neb);
                                }
                            }
                        }

                        bodies.remove(absorbed_idx);
                        bodies.extend(spawned);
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
        if body.is_star() || body.is_compact() || body.is_nebula() {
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
