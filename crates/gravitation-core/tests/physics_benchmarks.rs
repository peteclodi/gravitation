use gravitation_core::units::{
    km_to_au, schwarzschild_radius_au, C_AU_PER_DAY, EARTH_MASS_SOLAR, G, JULIAN_CENTURY_DAYS,
    MERCURY_MASS_SOLAR, RAD_TO_ARCSEC,
};
use gravitation_core::{
    analyze_orbital_elements, compute_roche_limit_au, zero_barycenter_momentum, Body, BodyKind,
    OrbitClassification, PhysicsConfig, RelativityMode, ScenarioKind, SimEvent, Simulation, Vec3,
};

fn lrl_perihelion_angle(r_vec: Vec3, v_vec: Vec3, mu: f64) -> f64 {
    let r = r_vec.norm();
    let h = r_vec.cross(v_vec);
    let e_vec = v_vec.cross(h) / mu - r_vec / r;
    e_vec.y.atan2(e_vec.x)
}

#[test]
fn kepler_two_body_energy_conservation_10000_orbits() {
    let mut cfg = PhysicsConfig {
        relativity_mode: RelativityMode::NewtonianOnly,
        enable_collisions: false,
        enable_roche_disruption: false,
        ias15_tolerance: 1e-11,
        max_dt_days: 50.0,
        ..PhysicsConfig::default()
    };
    cfg.min_dt_days = 1e-12;

    let mut sim = Simulation::new(cfg);
    let m1 = 1.0;
    let m2 = EARTH_MASS_SOLAR;
    let mu = G * (m1 + m2);
    let a = 1.0;
    let e = 0.5;
    let r_peri = a * (1.0 - e);
    let v_peri = (mu * (1.0 + e) / r_peri).sqrt();
    let period = 2.0 * std::f64::consts::PI * (a * a * a / mu).sqrt();

    let mut b1 = Body::from_preset(1, BodyKind::Sun, Vec3::ZERO, Vec3::ZERO);
    b1.mass = m1;
    let mut b2 = Body::from_preset(
        2,
        BodyKind::Earth,
        Vec3::new(r_peri, 0.0, 0.0),
        Vec3::new(0.0, v_peri, 0.0),
    );
    b2.mass = m2;
    sim.add_body(b1);
    sim.add_body(b2);
    sim.zero_barycenter_momentum();

    let d0 = sim.diagnostics();
    let num_orbits = 10_000.0;
    sim.step(period * num_orbits);
    let d1 = sim.diagnostics();

    let rel_d_energy = (d1.total_energy - d0.total_energy).abs() / d0.total_energy.abs();
    let rel_d_l = (d1.angular_momentum - d0.angular_momentum).norm() / d0.angular_momentum.norm();
    let abs_d_p = (d1.linear_momentum - d0.linear_momentum).norm();

    eprintln!(
        "[Kepler 10,000 orbits e=0.5] |dE/E0|={rel_d_energy:.3e}, |dL/L0|={rel_d_l:.3e}, |dP|={abs_d_p:.3e}"
    );
    assert!(
        rel_d_energy < 1e-13,
        "Energy drift too high: {rel_d_energy}"
    );
    assert!(
        rel_d_l < 1e-14,
        "Angular momentum drift too high: {rel_d_l}"
    );
    assert!(abs_d_p < 1e-14, "Linear momentum drift too high: {abs_d_p}");
}

#[test]
fn chaotic_six_body_momentum_conservation_and_merger() {
    let cfg = PhysicsConfig {
        relativity_mode: RelativityMode::NewtonianOnly,
        enable_collisions: false,
        enable_roche_disruption: false,
        ias15_tolerance: 1e-10,
        ..PhysicsConfig::default()
    };
    let mut sim = Simulation::new(cfg);

    let placements = [
        (
            BodyKind::BlueGiant,
            Vec3::new(-1.2, 0.4, 0.1),
            Vec3::new(0.002, -0.004, 0.0),
        ),
        (
            BodyKind::Sun,
            Vec3::new(1.5, -0.2, -0.05),
            Vec3::new(-0.008, 0.011, 0.001),
        ),
        (
            BodyKind::RedDwarf,
            Vec3::new(0.2, 1.8, 0.0),
            Vec3::new(0.015, -0.005, -0.001),
        ),
        (
            BodyKind::Jupiter,
            Vec3::new(-0.5, -1.3, 0.2),
            Vec3::new(0.018, 0.007, 0.0),
        ),
        (
            BodyKind::Earth,
            Vec3::new(0.7, -0.8, 0.0),
            Vec3::new(-0.009, 0.019, 0.0),
        ),
        (
            BodyKind::Moon,
            Vec3::new(0.72, -0.8, 0.01),
            Vec3::new(-0.009, 0.020, 0.0),
        ),
    ];
    for (kind, pos, vel) in placements {
        sim.add_preset_body(kind, pos, vel);
    }
    sim.zero_barycenter_momentum();

    let d0 = sim.diagnostics();
    for _ in 0..20 {
        sim.step(20.0);
    }
    let d1 = sim.diagnostics();

    let abs_d_p = (d1.linear_momentum - d0.linear_momentum).norm();
    let rel_d_l = (d1.angular_momentum - d0.angular_momentum).norm() / d0.angular_momentum.norm();
    eprintln!("[Chaotic 6-body] |dP|={abs_d_p:.3e}, |dL/L0|={rel_d_l:.3e}");
    assert!(abs_d_p < 1e-14, "Linear momentum drift: {abs_d_p}");
    assert!(rel_d_l < 1e-14, "Angular momentum drift: {rel_d_l}");

    // Test exact momentum conservation across an inelastic head-on merger.
    let merger_cfg = PhysicsConfig {
        relativity_mode: RelativityMode::NewtonianOnly,
        enable_collisions: true,
        enable_roche_disruption: false,
        ..PhysicsConfig::default()
    };
    let mut msim = Simulation::new(merger_cfg);
    msim.add_preset_body(
        BodyKind::Sun,
        Vec3::new(-0.01, 0.0, 0.0),
        Vec3::new(0.015, 0.0, 0.0),
    );
    msim.add_preset_body(
        BodyKind::Jupiter,
        Vec3::new(0.01, 0.0, 0.0),
        Vec3::new(-0.01, 0.0, 0.0),
    );
    let m0 = msim.diagnostics();
    let mut merged = false;
    for _ in 0..40 {
        msim.step(0.025);
        if msim
            .drain_events()
            .iter()
            .any(|ev| matches!(ev, SimEvent::Merger { .. }))
        {
            merged = true;
            break;
        }
    }
    let m1 = msim.diagnostics();
    assert!(merged, "Expected head-on Sun-Jupiter merger");
    assert_eq!(msim.bodies().len(), 1);
    let dp_merge = (m1.linear_momentum - m0.linear_momentum).norm();
    let dm_merge = (m1.total_mass - m0.total_mass).abs();
    eprintln!("[Merger] |dP|={dp_merge:.3e}, |dM|={dm_merge:.3e}");
    assert!(dp_merge < 1e-14, "Merger momentum drift: {dp_merge}");
    assert!(dm_merge < 1e-14, "Merger mass drift: {dm_merge}");
}

#[test]
fn mercury_1pn_perihelion_precession() {
    let cfg = PhysicsConfig {
        relativity_mode: RelativityMode::PostNewtonian1PN,
        enable_collisions: false,
        enable_roche_disruption: false,
        ias15_tolerance: 1e-11,
        max_dt_days: 5.0,
        ..PhysicsConfig::default()
    };
    let mut sim = Simulation::new(cfg);

    let m_sun = 1.0;
    let m_merc = MERCURY_MASS_SOLAR;
    let mu = G * (m_sun + m_merc);
    let a = 0.387_098_93;
    let e = 0.205_630_69;
    let r_peri = a * (1.0 - e);
    let v_peri = (mu * (1.0 + e) / r_peri).sqrt();

    let mut bodies = vec![
        Body::from_preset(1, BodyKind::Sun, Vec3::ZERO, Vec3::ZERO),
        Body::from_preset(
            2,
            BodyKind::Mercury,
            Vec3::new(r_peri, 0.0, 0.0),
            Vec3::new(0.0, v_peri, 0.0),
        ),
    ];
    bodies[0].mass = m_sun;
    bodies[1].mass = m_merc;
    zero_barycenter_momentum(&mut bodies);
    for b in bodies {
        sim.add_body(b);
    }

    // Track exact perihelion passages (r . v crossing from negative to positive).
    let sub_dt = 0.25;
    let total_orbits = 100;
    let orbital_period = 2.0 * std::f64::consts::PI * (a * a * a / mu).sqrt();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let max_steps = ((orbital_period * (total_orbits as f64 + 1.0)) / sub_dt).ceil() as usize;

    let mut perihelia: Vec<(f64, f64)> = Vec::with_capacity(total_orbits + 1);
    let mut prev_r_vec = sim.bodies()[1].position - sim.bodies()[0].position;
    let mut prev_v_vec = sim.bodies()[1].velocity - sim.bodies()[0].velocity;
    let mut prev_rv = prev_r_vec.dot(prev_v_vec);
    let mut prev_t = sim.time_days();

    for _ in 0..max_steps {
        sim.step(sub_dt);
        let r_vec = sim.bodies()[1].position - sim.bodies()[0].position;
        let v_vec = sim.bodies()[1].velocity - sim.bodies()[0].velocity;
        let rv = r_vec.dot(v_vec);
        let t = sim.time_days();

        if prev_rv < 0.0 && rv >= 0.0 {
            // Linearly refine perihelion crossing for exact angle measurement.
            let frac = -prev_rv / (rv - prev_rv);
            let r_cross = prev_r_vec + (r_vec - prev_r_vec) * frac;
            let v_cross = prev_v_vec + (v_vec - prev_v_vec) * frac;
            let t_cross = prev_t + frac * (t - prev_t);
            let angle = r_cross.y.atan2(r_cross.x);
            let _ = v_cross;
            perihelia.push((t_cross, angle));
            if perihelia.len() > total_orbits {
                break;
            }
        }
        prev_r_vec = r_vec;
        prev_v_vec = v_vec;
        prev_rv = rv;
        prev_t = t;
    }

    assert!(perihelia.len() >= 100, "Did not capture 100 perihelia");
    let (t0, ang0) = perihelia[0];
    let (t1, ang1) = *perihelia.last().unwrap();
    let d_ang = (ang1 - ang0).rem_euclid(2.0 * std::f64::consts::PI);
    let d_ang_signed = if d_ang > std::f64::consts::PI {
        d_ang - 2.0 * std::f64::consts::PI
    } else {
        d_ang
    };
    let arcsec_per_century = d_ang_signed * RAD_TO_ARCSEC * (JULIAN_CENTURY_DAYS / (t1 - t0));

    let exact_per_orbit =
        6.0 * std::f64::consts::PI * mu / (C_AU_PER_DAY * C_AU_PER_DAY * a * (1.0 - e * e));
    let exact_arcsec_per_century =
        exact_per_orbit * RAD_TO_ARCSEC * (JULIAN_CENTURY_DAYS / orbital_period);

    let rel_err = (arcsec_per_century - exact_arcsec_per_century).abs() / exact_arcsec_per_century;
    eprintln!(
        "[Mercury 1PN] measured={arcsec_per_century:.4}\"/cy, exact={exact_arcsec_per_century:.4}\"/cy, rel_err={rel_err:.4e}"
    );
    assert!(
        rel_err < 0.001,
        "Mercury precession error too large: {arcsec_per_century} vs {exact_arcsec_per_century}"
    );
    assert!(
        (arcsec_per_century - 42.98).abs() < 0.05,
        "Expected ~42.98\"/cy, got {arcsec_per_century}"
    );
}

#[test]
fn binary_pulsar_25pn_peters_mathews_inspiral() {
    for eccentricity in [0.0_f64, 0.3_f64] {
        let cfg = PhysicsConfig {
            relativity_mode: RelativityMode::PostNewtonianFull,
            enable_collisions: false,
            enable_roche_disruption: false,
            ias15_tolerance: 1e-11,
            max_dt_days: 0.001,
            ..PhysicsConfig::default()
        };
        let mut sim = Simulation::new(cfg);

        let m1 = 1.4;
        let m2 = 1.4;
        let m_tot = m1 + m2;
        let mu = G * m_tot;
        let a0 = 0.002; // r_s / a0 ~ 1.4e-5 so pure 2.5PN Peters-Mathews dominates cleanly.
        let r_peri = a0 * (1.0 - eccentricity);
        let v_peri = (mu * (1.0 + eccentricity) / r_peri).sqrt();

        let mut p1 = Body::from_preset(1, BodyKind::NeutronStar, Vec3::ZERO, Vec3::ZERO);
        let mut p2 = Body::from_preset(
            2,
            BodyKind::NeutronStar,
            Vec3::new(r_peri, 0.0, 0.0),
            Vec3::new(0.0, v_peri, 0.0),
        );
        p1.mass = m1;
        p2.mass = m2;
        sim.add_body(p1);
        sim.add_body(p2);
        sim.zero_barycenter_momentum();

        // Compare against pure 1PN twin simulation to cancel gauge/1PN osculating offset.
        let mut cfg_1pn = sim.config().clone();
        cfg_1pn.relativity_mode = RelativityMode::PostNewtonian1PN;
        let mut sim_1pn = Simulation::new(cfg_1pn);
        for b in sim.bodies() {
            sim_1pn.add_body(b.clone());
        }

        let period = 2.0 * std::f64::consts::PI * (a0 * a0 * a0 / mu).sqrt();
        let total_time = period * 50.0;
        sim.step(total_time);
        sim_1pn.step(total_time);

        let semi_major = |s: &Simulation| -> f64 {
            let r = s.bodies()[1].position - s.bodies()[0].position;
            let v = s.bodies()[1].velocity - s.bodies()[0].velocity;
            let eps = 0.5 * v.norm_sq() - mu / r.norm();
            -mu / (2.0 * eps)
        };
        let a_full = semi_major(&sim);
        let a_1pn = semi_major(&sim_1pn);
        let da_dt_num = (a_full - a_1pn) / total_time;

        // Peters (1964) analytical secular decay rate.
        let e2 = eccentricity * eccentricity;
        let f_e = (1.0 + (73.0 / 24.0) * e2 + (37.0 / 96.0) * e2 * e2) / (1.0 - e2).powf(3.5);
        let da_dt_exact =
            -(64.0 / 5.0) * G.powi(3) * m1 * m2 * m_tot / (C_AU_PER_DAY.powi(5) * a0.powi(3)) * f_e;

        let rel_err = (da_dt_num - da_dt_exact).abs() / da_dt_exact.abs();
        eprintln!(
            "[2.5PN Inspiral e={eccentricity}] num={da_dt_num:.6e}, exact={da_dt_exact:.6e}, rel_err={rel_err:.4e}"
        );
        assert!(
            rel_err < 0.01,
            "2.5PN inspiral mismatch for e={eccentricity}: num={da_dt_num}, exact={da_dt_exact}"
        );
    }
}

#[test]
fn gravitational_time_dilation_schwarzschild_limit() {
    let cfg = PhysicsConfig {
        relativity_mode: RelativityMode::PostNewtonianFull,
        enable_collisions: false,
        enable_roche_disruption: false,
        ..PhysicsConfig::default()
    };
    let mut sim = Simulation::new(cfg);

    let bh_mass = 10.0;
    let r_s = schwarzschild_radius_au(bh_mass, C_AU_PER_DAY);
    let r_probe = 10.0 * r_s;

    let mut bh = Body::from_preset(1, BodyKind::BlackHole, Vec3::ZERO, Vec3::ZERO);
    bh.mass = bh_mass;
    let probe = Body::from_preset(
        2,
        BodyKind::AtomicClockProbe,
        Vec3::new(r_probe, 0.0, 0.0),
        Vec3::ZERO,
    );
    sim.add_body(bh);
    sim.add_body(probe);

    let expected_rate = (1.0 - r_s / r_probe).sqrt();
    let actual_rate = sim.bodies()[1].proper_time_rate;
    let rate_err = (actual_rate - expected_rate).abs();
    eprintln!(
        "[Time Dilation static r=10rs] actual={actual_rate:.15}, exact={expected_rate:.15}, err={rate_err:.3e}"
    );
    assert!(rate_err < 1e-15, "Static dilation mismatch: {rate_err}");

    // Circular orbit at r = 100 r_s: exact Schwarzschild circular proper-time rate sqrt(1 - 3 r_s / (2 r)).
    let r_circ = 100.0 * r_s;
    let v_circ = (G * bh_mass / r_circ).sqrt();
    sim.add_preset_body(
        BodyKind::AtomicClockProbe,
        Vec3::new(r_circ, 0.0, 0.0),
        Vec3::new(0.0, v_circ, 0.0),
    );
    let expected_circ = (1.0 - 1.5 * r_s / r_circ).sqrt();
    let actual_circ = sim.bodies()[2].proper_time_rate;
    let circ_err = (actual_circ - expected_circ).abs();
    eprintln!(
        "[Time Dilation circular r=100rs] actual={actual_circ:.15}, exact={expected_circ:.15}, err={circ_err:.3e}"
    );
    assert!(circ_err < 1e-12, "Circular dilation mismatch: {circ_err}");

    // Advance clock briefly (well under one orbital period at 100 r_s) without falling into BH.
    let mut circ_sim = Simulation::new(PhysicsConfig {
        relativity_mode: RelativityMode::PostNewtonianFull,
        enable_collisions: false,
        enable_roche_disruption: false,
        ..PhysicsConfig::default()
    });
    let mut bh2 = Body::from_preset(1, BodyKind::BlackHole, Vec3::ZERO, Vec3::ZERO);
    bh2.mass = bh_mass;
    circ_sim.add_body(bh2);
    circ_sim.add_preset_body(
        BodyKind::AtomicClockProbe,
        Vec3::new(r_circ, 0.0, 0.0),
        Vec3::new(0.0, v_circ, 0.0),
    );
    let dt = 1e-10;
    circ_sim.step(dt);
    let integrated_rate = circ_sim.bodies()[1].proper_time / dt;
    eprintln!(
        "[Time Dilation integrated] actual={integrated_rate:.15}, exact={expected_circ:.15}, err={:.3e}",
        (integrated_rate - expected_circ).abs()
    );
    assert!((integrated_rate - expected_circ).abs() < 1e-10);
}

#[test]
fn hierarchical_moon_earth_sun_auto_orbit_snap() {
    let cfg = PhysicsConfig {
        relativity_mode: RelativityMode::NewtonianOnly,
        enable_collisions: false,
        enable_roche_disruption: false,
        ias15_tolerance: 1e-10,
        ..PhysicsConfig::default()
    };

    // 1. Isolated Earth-Moon check (eccentricity stays < 1e-12).
    let mut iso = Simulation::new(cfg.clone());
    iso.add_preset_body(BodyKind::Earth, Vec3::ZERO, Vec3::ZERO);
    let lunar_dist = km_to_au(384_400.0);
    let (_, sol_iso) = iso.add_body_auto_orbit(
        BodyKind::Moon,
        Vec3::new(lunar_dist, 0.0, 0.0),
        false,
        Vec3::UNIT_Z,
        true,
    );
    assert!(sol_iso.is_some());
    let elem0 = analyze_orbital_elements(
        iso.bodies(),
        0,
        iso.bodies()[1].position,
        iso.bodies()[1].velocity,
        iso.bodies()[1].mass,
        iso.bodies()[1].radius,
    );
    assert!(
        elem0.eccentricity < 1e-12,
        "Initial e0={}",
        elem0.eccentricity
    );
    assert_eq!(elem0.classification, OrbitClassification::StableCircular);
    iso.step(50.0 * 27.321_66);
    let elem_iso = analyze_orbital_elements(
        iso.bodies(),
        0,
        iso.bodies()[1].position,
        iso.bodies()[1].velocity,
        iso.bodies()[1].mass,
        iso.bodies()[1].radius,
    );
    assert!(elem_iso.eccentricity < 1e-12);

    // 2. Full Sun-Earth-Moon hierarchical auto-orbit placement around MOVING Earth.
    let mut sim = Simulation::new(cfg);
    sim.add_preset_body(BodyKind::Sun, Vec3::ZERO, Vec3::ZERO);
    sim.add_body_auto_orbit(
        BodyKind::Earth,
        Vec3::new(1.0, 0.0, 0.0),
        false,
        Vec3::UNIT_Z,
        true,
    );
    // Advance Earth ~45 days so it's moving swiftly in an arbitrary direction.
    sim.step(45.0);

    let earth_pos = sim.bodies()[1].position;
    let moon_pos = earth_pos + Vec3::new(lunar_dist, 0.0, 0.0);
    let (_, sol) = sim.add_body_auto_orbit(BodyKind::Moon, moon_pos, false, Vec3::UNIT_Z, true);
    let sol = sol.expect("Moon must attach to Earth's Hill sphere");
    assert_eq!(
        sol.parent_id,
        sim.bodies()[1].id,
        "Moon should orbit Earth, not Sun"
    );

    let e_start = analyze_orbital_elements(
        sim.bodies(),
        1,
        sim.bodies()[2].position,
        sim.bodies()[2].velocity,
        sim.bodies()[2].mass,
        sim.bodies()[2].radius,
    );
    assert!(e_start.eccentricity < 1e-12);

    let mut min_r = f64::INFINITY;
    let mut max_r = 0.0_f64;
    let mut max_e = 0.0_f64;
    for _ in 0..50 {
        sim.step(27.321_66);
        let r = sim.bodies()[2].position.distance(sim.bodies()[1].position);
        min_r = min_r.min(r);
        max_r = max_r.max(r);
        let el = analyze_orbital_elements(
            sim.bodies(),
            1,
            sim.bodies()[2].position,
            sim.bodies()[2].velocity,
            sim.bodies()[2].mass,
            sim.bodies()[2].radius,
        );
        max_e = max_e.max(el.eccentricity);
    }
    eprintln!(
        "[Sun-Earth-Moon 50 lunar orbits] r/r0 in [{:.4}, {:.4}], max_e={max_e:.4}",
        min_r / lunar_dist,
        max_r / lunar_dist
    );
    assert!(min_r > 0.90 * lunar_dist && max_r < 1.10 * lunar_dist);
    // Real solar tidal perturbation (variation + evection) induces ~0.03 osculating eccentricity
    // even from an initially exact circular orbit.
    assert!(
        max_e < 0.04,
        "Solar tidal eccentricity grew too large: {max_e}"
    );
}

#[test]
fn roche_limit_radiative_climate_and_all_presets() {
    // 1. Radiative climate check.
    let mut sim = Simulation::new(PhysicsConfig::default());
    sim.add_preset_body(BodyKind::Sun, Vec3::ZERO, Vec3::ZERO);
    let earth_id = sim.add_preset_body(BodyKind::Earth, Vec3::new(1.0, 0.0, 0.0), Vec3::ZERO);
    let t_1au = sim
        .bodies()
        .iter()
        .find(|b| b.id == earth_id)
        .unwrap()
        .effective_temp_k;
    assert!((285.0..=291.0).contains(&t_1au), "Earth 1 AU temp={t_1au}");

    sim.remove_body(earth_id);
    let far_id = sim.add_preset_body(BodyKind::Earth, Vec3::new(3.0, 0.0, 0.0), Vec3::ZERO);
    let t_3au = sim
        .bodies()
        .iter()
        .find(|b| b.id == far_id)
        .unwrap()
        .effective_temp_k;
    assert!(t_3au < 180.0, "Earth 3 AU should freeze: {t_3au}");

    sim.remove_body(far_id);
    let hot_id = sim.add_preset_body(BodyKind::Earth, Vec3::new(0.4, 0.0, 0.0), Vec3::ZERO);
    let t_04au = sim
        .bodies()
        .iter()
        .find(|b| b.id == hot_id)
        .unwrap()
        .effective_temp_k;
    assert!(t_04au > 400.0, "Earth 0.4 AU should boil: {t_04au}");

    // 2. Roche tidal disruption check.
    let mut rsim = Simulation::new(PhysicsConfig {
        enable_collisions: false,
        enable_roche_disruption: true,
        ..PhysicsConfig::default()
    });
    rsim.add_preset_body(BodyKind::Jupiter, Vec3::ZERO, Vec3::ZERO);
    let mut icy_moon =
        Body::from_preset(2, BodyKind::Moon, Vec3::new(0.0007, 0.0, 0.0), Vec3::ZERO);
    icy_moon.is_fluid = true;
    let roche = compute_roche_limit_au(&rsim.bodies()[0], &icy_moon).unwrap();
    assert!(
        roche > 0.0007,
        "Expected Jupiter fluid Roche limit > 0.0007 AU, got {roche}"
    );
    rsim.add_body(icy_moon);
    rsim.step(0.001);
    let events = rsim.drain_events();
    assert!(
        events
            .iter()
            .any(|ev| matches!(ev, SimEvent::RocheDisruption { .. })),
        "Expected Roche disruption event inside {roche} AU"
    );

    // 3. Verify all 7 preset scenarios build and step cleanly without NaNs.
    let all_scenarios = [
        ScenarioKind::BlankCosmos,
        ScenarioKind::OurSolarSystem,
        ScenarioKind::MassiveVsCompact,
        ScenarioKind::BinaryPulsarInspiral,
        ScenarioKind::JupiterGravityAssist,
        ScenarioKind::EinsteinsRelativityLab,
        ScenarioKind::RocheTidalShredding,
    ];
    for kind in all_scenarios {
        let mut s = Simulation::from_scenario(kind, PhysicsConfig::default());
        s.step(0.01);
        for body in s.bodies() {
            assert!(body.position.is_finite(), "Non-finite position in {kind:?}");
            assert!(body.velocity.is_finite(), "Non-finite velocity in {kind:?}");
            assert!(
                body.proper_time.is_finite() && body.proper_time_rate.is_finite(),
                "Non-finite proper time in {kind:?}"
            );
        }
    }
    let _ = lrl_perihelion_angle(Vec3::UNIT_X, Vec3::UNIT_Y, 1.0);
}
