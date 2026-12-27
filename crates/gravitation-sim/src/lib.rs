//! Shared pure-Rust simulation runtime uniting `gravitation-core` physics with
//! host-bound planetary rings, retarded-time GW ripples, debris pools, spaceship flight
//! and collision shields, and the authoritative body/scenario catalog.

pub use gravitation_core;

pub mod catalog;
pub mod challenges;
pub mod codes;
pub mod gw;
pub mod label_lod;
pub mod particles;
pub mod runtime;
pub mod spaceship;

pub use catalog::{
    build_spaceship_obstacles, catalog_entry, compute_exhibit_radius_au, dock_catalog,
    scenario_descriptor, scenario_descriptors, BodyCatalogEntry, BodyCategory, ScenarioDescriptor,
};
pub use challenges::{
    ChallengeId, ChallengeSnapshot, ChallengeStatus, ChallengeTracker, GoldilocksZoneState,
};
pub use codes::{
    decode_body_kind, decode_relativity_mode, decode_scenario_kind, encode_body_kind,
    encode_orbit_classification, encode_relativity_mode, encode_scenario_kind,
};
pub use gw::{GwHistoryRing, GwSample, GW_HISTORY_CAPACITY};
pub use label_lod::{
    classify_label_significance, filter_projected_labels, FilteredLabelRef, LabelCandidate,
    LabelDetailLevel, LabelSignificance,
};
pub use particles::{
    TestParticleCloud, Xorshift64, MAX_DEFAULT_PARTICLES, PARTICLE_STRIDE, SATURN_AXIAL_TILT_RAD,
    URANUS_AXIAL_TILT_RAD,
};
pub use runtime::{
    SimRuntime, AUTO_ORBIT_LEN, BODY_STRIDE, DIAGNOSTICS_LEN, EVENT_STRIDE, PREVIEW_ELEMENTS_LEN,
};
pub use spaceship::{
    resolve_spaceship_collision, SpaceshipCollisionResult, SpaceshipInput, SpaceshipObstacle,
    SpaceshipRadarContact, SpaceshipState, SpaceshipTelemetry, AUTO_ZOOM_STANDOFF_KM,
    DEFAULT_CRUISE_SPEED_AU_PER_SEC, MAX_CRUISE_SPEED_AU_PER_SEC, MAX_PITCH_RAD,
    MIN_CRUISE_SPEED_AU_PER_SEC, MIN_PITCH_RAD,
};

#[cfg(test)]
mod tests {
    use gravitation_core::units::{km_to_au, G, SATURN_RADIUS_AU, URANUS_RADIUS_AU};
    use gravitation_core::{BodyKind, OrbitClassification, RelativityMode, ScenarioKind, Vec3};

    use super::*;

    #[test]
    fn solar_system_packs_floating_origin_buffers_and_rings() {
        let mut rt = SimRuntime::new(ScenarioKind::OurSolarSystem);
        assert_eq!(rt.body_count(), 15);
        assert_eq!(rt.particle_count(), 2_820);
        assert_eq!(rt.render_f32().len(), 15 * BODY_STRIDE);

        let earth_pos = rt.bodies()[3].position;
        rt.sync_render_buffers(earth_pos);
        let base = 3 * BODY_STRIDE;
        assert!(rt.render_f32()[base].abs() < 1e-6);
        assert!(rt.render_f32()[base + 1].abs() < 1e-6);
        assert!(rt.render_f32()[base + 2].abs() < 1e-6);

        rt.step(1.0);
        rt.update_spacetime_grid(Vec3::ZERO, 12.0, 16, 1.0);
        assert_eq!(rt.spacetime_grid_f32().len(), 17 * 17);
        assert!(rt.spacetime_grid_f32().iter().all(|v| v.is_finite()));
    }

    #[test]
    fn auto_orbit_and_prediction_buffers_populate() {
        let mut rt = SimRuntime::new(ScenarioKind::BlankCosmos);
        let sun_id = rt.add_preset_body(BodyKind::Sun, Vec3::ZERO, Vec3::ZERO);
        assert_eq!(sun_id, 1);

        let found =
            rt.compute_auto_orbit_into_scratch(BodyKind::Earth, Vec3::new(1.0, 0.0, 0.0), false);
        assert!(found);
        assert!((rt.auto_orbit_f64()[0] - 1.0).abs() < 1e-12);
        let vy = rt.auto_orbit_f64()[2];
        assert!(vy > 0.01);

        let class = rt.predict_placement(
            BodyKind::Earth,
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, vy, 0.0),
            48,
            true,
        );
        assert_eq!(class, OrbitClassification::StableCircular);
        assert_eq!(rt.preview_comoving_f32().len(), 48 * 3);
        assert_eq!(rt.preview_world_f32().len(), 48 * 3);
        assert!(rt.preview_elements_f64()[2] < 1e-3);
    }

    #[test]
    fn roche_scenario_disrupts_and_spawns_debris() {
        let mut rt = SimRuntime::new(ScenarioKind::RocheTidalShredding);
        rt.set_collisions_enabled(false);
        for _ in 0..40 {
            rt.step(0.005);
            if !rt.events_f64().is_empty() {
                break;
            }
        }
        assert!(rt.events_f64().len() >= EVENT_STRIDE);
        assert!(rt.particle_count() > 0);
    }

    #[test]
    fn gw_retarded_ripples_populate_for_binary_pulsar_and_silence_in_newtonian() {
        let mut rt = SimRuntime::new(ScenarioKind::BinaryPulsarInspiral);
        rt.set_speed_of_light_scale(0.1);
        for _ in 0..24 {
            rt.step(0.0005);
        }
        rt.update_spacetime_grid(Vec3::ZERO, 0.006, 20, 1.5);
        assert_eq!(rt.spacetime_ripple_f32().len(), 21 * 21);
        assert!(rt.spacetime_ripple_f32().iter().all(|v| v.is_finite()));
        let max_pn = rt
            .spacetime_ripple_f32()
            .iter()
            .fold(0.0_f32, |acc, v| acc.max(v.abs()));
        assert!(
            max_pn > 1e-4,
            "expected active GW ripple amplitude, got {max_pn}"
        );

        rt.set_relativity_mode(RelativityMode::NewtonianOnly);
        rt.load_scenario(ScenarioKind::BinaryPulsarInspiral);
        for _ in 0..10 {
            rt.step(0.0005);
        }
        rt.update_spacetime_grid(Vec3::ZERO, 0.006, 16, 1.5);
        let max_newt = rt
            .spacetime_ripple_f32()
            .iter()
            .fold(0.0_f32, |acc, v| acc.max(v.abs()));
        assert!(
            max_newt < 1e-9,
            "expected silent Newtonian grid, got {max_newt}"
        );
    }

    #[test]
    fn roche_tidal_stream_cools_smoothly_and_merger_avoids_particle_flood() {
        let mut rt = SimRuntime::new(ScenarioKind::BlankCosmos);
        rt.add_preset_body(BodyKind::Sun, Vec3::ZERO, Vec3::ZERO);
        rt.add_preset_body(
            BodyKind::Earth,
            Vec3::new(0.004, 0.0, 0.0),
            Vec3::new(-0.1, 0.0, 0.0),
        );
        let mut saw_merger = false;
        for _ in 0..40 {
            rt.step(0.005);
            if rt.events_f64().len() >= EVENT_STRIDE {
                saw_merger = true;
                break;
            }
        }
        assert!(saw_merger);
        assert!(rt.gw_ringdown_amp() > 0.0);
        assert_eq!(rt.particle_count(), 0);

        // Roche tidal disruption still creates a glowing particle stream that cools smoothly.
        let mut roche_rt = SimRuntime::new(ScenarioKind::RocheTidalShredding);
        for _ in 0..120 {
            roche_rt.step(0.02);
            if roche_rt.particle_count() > 0 {
                break;
            }
        }
        assert!(roche_rt.particle_count() > 0);
        let initial_hot = roche_rt
            .particles()
            .temp_norm()
            .iter()
            .copied()
            .fold(0.0_f32, f32::max);
        assert!(initial_hot > 0.3);

        roche_rt.step(20.0);
        let cooled_max = roche_rt
            .particles()
            .temp_norm()
            .iter()
            .copied()
            .fold(0.0_f32, f32::max);
        assert!(
            cooled_max < initial_hot,
            "expected tidal stream cooling: {cooled_max} < {initial_hot}"
        );
    }

    #[test]
    fn reposition_body_moves_and_reorbits_cleanly() {
        let mut rt = SimRuntime::new(ScenarioKind::BlankCosmos);
        rt.add_preset_body(BodyKind::Sun, Vec3::ZERO, Vec3::ZERO);
        let earth_id =
            rt.add_body_auto_orbit(BodyKind::Earth, Vec3::new(1.0, 0.0, 0.0), false, false);

        assert!(rt.reposition_body(earth_id, Vec3::new(2.0, 0.0, 0.0), true, false));
        rt.sync_render_buffers(Vec3::ZERO);

        let base = BODY_STRIDE;
        assert!((rt.render_f32()[base] - 2.0).abs() < 1e-5);
        assert!(rt.render_f32()[base + 1].abs() < 1e-5);

        let vy = f64::from(rt.render_f32()[base + 5]);
        let expected_v = (G / 2.0).sqrt();
        assert!(
            (vy - expected_v).abs() / expected_v < 1e-3,
            "expected circular speed {expected_v}, got {vy}"
        );
        assert!(rt.render_f32().iter().all(|v| v.is_finite()));
    }

    #[test]
    fn saturn_rings_remain_bound_at_high_time_warp() {
        let mut rt = SimRuntime::new(ScenarioKind::OurSolarSystem);
        assert_eq!(rt.particle_count(), 2_820);
        for _ in 0..60 {
            rt.step(6.0);
        }
        let saturn = rt
            .bodies()
            .iter()
            .find(|b| b.kind == BodyKind::Saturn)
            .expect("Saturn must exist in OurSolarSystem");
        let uranus = rt
            .bodies()
            .iter()
            .find(|b| b.kind == BodyKind::Uranus)
            .expect("Uranus must exist in OurSolarSystem");

        let pos = rt.particles().positions();
        let cassini_lo = SATURN_RADIUS_AU * 1.94;
        let cassini_hi = SATURN_RADIUS_AU * 2.06;
        let encke_lo = SATURN_RADIUS_AU * 2.22;
        let encke_hi = SATURN_RADIUS_AU * 2.26;
        let mut max_uranus_abs_z = 0.0_f64;

        for i in 0..2_400 {
            let b3 = i * 3;
            let p = Vec3::new(pos[b3], pos[b3 + 1], pos[b3 + 2]);
            let dist = p.distance(saturn.position);
            assert!(
                (SATURN_RADIUS_AU * 1.22..=SATURN_RADIUS_AU * 2.38).contains(&dist),
                "Saturn ring particle {i} escaped to {dist} AU"
            );
            assert!(
                !(dist > cassini_lo && dist < cassini_hi),
                "Saturn ring particle {i} fell inside Cassini Division ({dist} AU)"
            );
            assert!(
                !(dist > encke_lo && dist < encke_hi),
                "Saturn ring particle {i} fell inside Encke Gap ({dist} AU)"
            );
        }

        for i in 2_400..2_820 {
            let b3 = i * 3;
            let p = Vec3::new(pos[b3], pos[b3 + 1], pos[b3 + 2]);
            let dist = p.distance(uranus.position);
            assert!(
                (URANUS_RADIUS_AU * 1.60..=URANUS_RADIUS_AU * 2.04).contains(&dist),
                "Uranus ring particle {i} escaped to {dist} AU"
            );
            max_uranus_abs_z = max_uranus_abs_z.max((p.z - uranus.position.z).abs());
        }
        assert!(
            max_uranus_abs_z > URANUS_RADIUS_AU * 1.4,
            "Expected Uranus rings to extend nearly pole-to-pole (|z|={max_uranus_abs_z})"
        );
    }

    #[test]
    fn spaceship_defaults_shields_radar_and_dilation() {
        let mut ship = SpaceshipState::new();
        assert!((ship.cruise_speed_au_per_sec() - 0.5).abs() < 1e-12);
        ship.enter_from_orbit_camera(Vec3::ZERO, 10.0, 0.0, 0.0);
        assert!(ship.is_active());

        // Test invert controls pitch sign.
        let p0 = ship.pitch_rad();
        ship.apply_look_delta(0.0, 100.0);
        assert!(ship.pitch_rad() < p0);
        ship.set_invert_controls(true);
        let p1 = ship.pitch_rad();
        ship.apply_look_delta(0.0, 100.0);
        assert!(ship.pitch_rad() > p1);

        // Collision prevention keeps ship outside shell and strips inward radial velocity.
        let obstacles = vec![
            SpaceshipObstacle {
                id: 1,
                name: "Sun".to_owned(),
                short_name: "Sun".to_owned(),
                accent_rgb: [1.0, 0.8, 0.3],
                mass_solar: 1.0,
                position: Vec3::ZERO,
                safe_radius_au: 1.0,
            },
            SpaceshipObstacle {
                id: 2,
                name: "Far BH".to_owned(),
                short_name: "BH".to_owned(),
                accent_rgb: [1.0, 0.6, 0.3],
                mass_solar: 10.0,
                position: Vec3::new(5.0, 0.0, 0.0),
                safe_radius_au: 0.2,
            },
        ];
        let res = resolve_spaceship_collision(
            Vec3::new(0.0, -0.5, 0.0),
            Vec3::new(0.3, 1.0, 0.0),
            &obstacles,
        );
        assert!(res.collision_shield_active);
        assert!((res.position.norm() - 1.0).abs() < 1e-12);
        assert!(res.velocity.y.abs() < 1e-12);
        assert!((res.velocity.x - 0.3).abs() < 1e-12);

        let standoff = km_to_au(AUTO_ZOOM_STANDOFF_KM);
        ship.warp_near_target(Vec3::ZERO, standoff);
        assert!((ship.position().norm() - standoff).abs() < 1e-12);

        let telemetry = ship.step(0.016, SpaceshipInput::default(), &obstacles);
        assert!(telemetry.active);
        assert!(telemetry.local_time_dilation < 1.0);
        assert_eq!(telemetry.radar_contacts.len(), 2);
        assert!(telemetry.radar_contacts[0].dist_au <= telemetry.radar_contacts[1].dist_au);
    }

    #[test]
    fn catalog_covers_all_body_and_scenario_kinds() {
        let kinds = [
            BodyKind::BlueGiant,
            BodyKind::Sun,
            BodyKind::RedDwarf,
            BodyKind::WhiteDwarf,
            BodyKind::Jupiter,
            BodyKind::Earth,
            BodyKind::Moon,
            BodyKind::NeutronStar,
            BodyKind::Pulsar,
            BodyKind::BlackHole,
            BodyKind::Mercury,
            BodyKind::Saturn,
            BodyKind::AtomicClockProbe,
            BodyKind::Custom,
            BodyKind::Magnetar,
            BodyKind::Venus,
            BodyKind::Mars,
            BodyKind::Uranus,
            BodyKind::Neptune,
            BodyKind::Io,
            BodyKind::Europa,
            BodyKind::Ganymede,
            BodyKind::Callisto,
            BodyKind::Titan,
        ];
        for kind in kinds {
            let entry = catalog_entry(kind);
            assert_eq!(entry.kind, kind);
            assert_ne!(entry.name, "");
        }
        assert_eq!(dock_catalog().len(), 25);

        let scenarios = [
            ScenarioKind::BlankCosmos,
            ScenarioKind::OurSolarSystem,
            ScenarioKind::MassiveVsCompact,
            ScenarioKind::BinaryPulsarInspiral,
            ScenarioKind::JupiterGravityAssist,
            ScenarioKind::EinsteinsRelativityLab,
            ScenarioKind::RocheTidalShredding,
            ScenarioKind::CollidingGalaxies,
        ];
        for s in scenarios {
            let desc = scenario_descriptor(s);
            assert_eq!(desc.kind, s);
            assert!(desc.default_camera_distance_au > 0.0);
        }
        assert_eq!(scenario_descriptors().len(), 8);
    }

    #[test]
    fn black_hole_preview_and_close_encounter_never_lock_up() {
        let mut rt = SimRuntime::new(ScenarioKind::OurSolarSystem);
        let start = std::time::Instant::now();
        let test_positions = [
            Vec3::new(1e-4, 0.0, 0.0),
            Vec3::new(0.01, 0.0, 0.0),
            Vec3::new(0.1, 0.0, 0.0),
            Vec3::new(0.39, 0.0, 0.0),
            Vec3::new(0.72, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.002, 0.0, 0.0),
            Vec3::new(1.52, 0.0, 0.0),
            Vec3::new(2.0, 0.5, 0.0),
            Vec3::new(3.0, -1.0, 0.0),
            Vec3::new(5.2, 0.0, 0.0),
            Vec3::new(0.0, 0.05, 0.0),
            Vec3::new(-0.4, -0.4, 0.0),
            Vec3::new(0.8, -0.8, 0.0),
            Vec3::new(-1.0, 0.0, 0.0),
            Vec3::new(1.2, 1.2, 0.0),
            Vec3::new(-2.5, 1.5, 0.0),
            Vec3::new(3.8, 2.2, 0.0),
            Vec3::new(-4.5, -0.5, 0.0),
            Vec3::new(5.0, 0.0, 0.0),
        ];

        for pos in test_positions {
            let found = rt.compute_auto_orbit_into_scratch(BodyKind::BlackHole, pos, false);
            let auto = rt.auto_orbit_f64();
            let vel = if found {
                Vec3::new(auto[1], auto[2], auto[3])
            } else {
                Vec3::ZERO
            };
            let _class = rt.predict_placement(BodyKind::BlackHole, pos, vel, 96, found);
            assert!(rt.preview_world_f32().iter().all(|v| v.is_finite()));
            assert!(rt.preview_comoving_f32().iter().all(|v| v.is_finite()));
        }
        assert!(
            start.elapsed().as_millis() < 500,
            "black hole preview sweep took too long: {:?}",
            start.elapsed()
        );

        let bh_start = std::time::Instant::now();
        rt.add_preset_body(BodyKind::BlackHole, Vec3::new(0.4, 0.0, 0.0), Vec3::ZERO);
        for _ in 0..5 {
            rt.step(1.0);
        }
        assert!(
            bh_start.elapsed().as_secs() < 5,
            "black hole encounter stepping took too long: {:?}",
            bh_start.elapsed()
        );
        for b in rt.bodies() {
            assert!(
                b.position.x.is_finite() && b.position.y.is_finite() && b.position.z.is_finite()
            );
        }
    }

    #[test]
    fn emergent_stellar_evolution_and_magnetar_preset() {
        use gravitation_core::units::{km_to_au, schwarzschild_radius_au, C_AU_PER_DAY};
        use gravitation_core::{Body, SimEvent};

        let mag = Body::from_preset(1, BodyKind::Magnetar, Vec3::ZERO, Vec3::ZERO);
        assert!(mag.is_compact());
        assert!((mag.mass - 1.8).abs() < 1e-12);
        assert!((mag.radius - km_to_au(12.0)).abs() < 1e-12);

        // Two 12 M_sun Blue Giants merging cross 20 M_sun -> Black Hole with Supernova
        // and eject 2 interactive Nebulae + 2 interactive Protostars while conserving mass.
        let mut rt_bh = SimRuntime::new(ScenarioKind::BlankCosmos);
        rt_bh.add_preset_body(BodyKind::BlueGiant, Vec3::ZERO, Vec3::ZERO);
        rt_bh.add_preset_body(BodyKind::BlueGiant, Vec3::new(0.01, 0.0, 0.0), Vec3::ZERO);
        rt_bh.step(0.01);
        assert_eq!(rt_bh.body_count(), 5);
        assert_eq!(
            rt_bh
                .bodies()
                .iter()
                .filter(|b| b.kind == BodyKind::Nebula)
                .count(),
            2
        );
        assert_eq!(
            rt_bh
                .bodies()
                .iter()
                .filter(|b| b.kind == BodyKind::Protostar)
                .count(),
            2
        );
        let bh = rt_bh
            .bodies()
            .iter()
            .find(|b| b.kind == BodyKind::BlackHole)
            .expect("expected Black Hole remnant");
        assert!((bh.radius - schwarzschild_radius_au(bh.mass, C_AU_PER_DAY)).abs() < 1e-12);
        let bh_total_mass: f64 = rt_bh.bodies().iter().map(|b| b.mass).sum();
        assert!((bh_total_mass - 24.0).abs() < 1e-12);
        assert_eq!(rt_bh.particle_count(), 0);
        let evs_bh = rt_bh.drain_recent_events();
        assert!(evs_bh.iter().any(|e| matches!(
            e,
            SimEvent::StellarEvolution {
                to_kind: BodyKind::BlackHole,
                is_supernova: true,
                ..
            }
        )));

        // Two 0.8 M_sun White Dwarfs merging cross Chandrasekhar (1.44 M_sun) -> Magnetar
        // + 2 interactive Nebulae + 2 interactive Protostars.
        let mut rt_mag = SimRuntime::new(ScenarioKind::BlankCosmos);
        rt_mag.add_preset_body(BodyKind::WhiteDwarf, Vec3::ZERO, Vec3::ZERO);
        rt_mag.add_preset_body(BodyKind::WhiteDwarf, Vec3::new(1e-5, 0.0, 0.0), Vec3::ZERO);
        rt_mag.step(0.01);
        assert_eq!(rt_mag.body_count(), 5);
        assert!(rt_mag.bodies().iter().any(|b| b.kind == BodyKind::Magnetar));
        assert_eq!(
            rt_mag
                .bodies()
                .iter()
                .filter(|b| b.kind == BodyKind::Nebula)
                .count(),
            2
        );
        assert_eq!(
            rt_mag
                .bodies()
                .iter()
                .filter(|b| b.kind == BodyKind::Protostar)
                .count(),
            2
        );
        let mag_total_mass: f64 = rt_mag.bodies().iter().map(|b| b.mass).sum();
        assert!((mag_total_mass - 1.6).abs() < 1e-12);
        let evs_mag = rt_mag.drain_recent_events();
        assert!(evs_mag.iter().any(|e| matches!(
            e,
            SimEvent::StellarEvolution {
                to_kind: BodyKind::Magnetar,
                is_supernova: true,
                ..
            }
        )));
    }

    #[test]
    fn mutual_star_gravity_pulls_sun_and_red_dwarf_together_without_tunneling() {
        let mut rt = SimRuntime::new(ScenarioKind::BlankCosmos);
        rt.add_preset_body(BodyKind::Sun, Vec3::ZERO, Vec3::ZERO);
        rt.add_preset_body(BodyKind::RedDwarf, Vec3::new(1.0, 0.0, 0.0), Vec3::ZERO);

        let mut merged = false;
        for _ in 0..40 {
            rt.step(6.0);
            if rt.bodies().iter().any(|b| b.kind == BodyKind::Nebula) {
                merged = true;
                break;
            }
            if rt.body_count() == 2 {
                // Verify exact Newton 3rd law motion: Sun moves +X, Red Dwarf moves -X toward barycenter.
                assert!(rt.bodies()[0].position.x > 0.0);
                assert!(rt.bodies()[1].position.x < 1.0);
            }
        }
        assert!(
            merged,
            "expected Sun and Red Dwarf to mutually fall together and spawn nebulae/protostars"
        );
        assert_eq!(
            rt.bodies()
                .iter()
                .filter(|b| b.kind == BodyKind::Nebula)
                .count(),
            2
        );
        assert_eq!(
            rt.bodies()
                .iter()
                .filter(|b| b.kind == BodyKind::Protostar)
                .count(),
            2
        );
        let total_mass: f64 = rt.bodies().iter().map(|b| b.mass).sum();
        assert!((total_mass - 1.25).abs() < 1e-12);
        let total_p = rt
            .bodies()
            .iter()
            .fold(Vec3::ZERO, |acc, b| acc + b.velocity * b.mass);
        // 1PN/2.5PN harmonic gauge allows O(v^2/c^2) ~5e-10 linear coordinate momentum shift.
        assert!(total_p.norm() < 1e-8, "momentum drift: {total_p:?}");
        assert_eq!(rt.particle_count(), 0);
    }

    #[test]
    fn sun_blue_giant_collision_emits_interactive_nebulae_and_protostars_without_particle_flood_or_lockup(
    ) {
        let mut rt = SimRuntime::new(ScenarioKind::OurSolarSystem);
        rt.step(3.0);
        rt.add_preset_body(BodyKind::BlueGiant, Vec3::new(0.35, 0.0, 0.0), Vec3::ZERO);

        let mut saw_nebula = false;
        let mut saw_protostar = false;
        let mut post_collision_frames = 0_usize;
        for _ in 0..260 {
            let t0 = rt.time_days();
            rt.step_bounded(0.5, 64);
            let dt = rt.time_days() - t0;
            assert!(
                rt.particle_count() <= 2_820,
                "collision must not flood particle pool: {}",
                rt.particle_count()
            );
            if rt.bodies().iter().any(|b| b.kind == BodyKind::Nebula) {
                saw_nebula = true;
            }
            if rt.bodies().iter().any(|b| b.kind == BodyKind::Protostar) {
                saw_protostar = true;
            }
            if saw_nebula && saw_protostar {
                post_collision_frames += 1;
                assert!(
                    dt > 0.25,
                    "post-collision orbit step stalled: dt={dt:.6} at frame {post_collision_frames}"
                );
                if post_collision_frames >= 200 {
                    break;
                }
            }
        }
        assert!(saw_nebula, "expected interactive Nebula remnants");
        assert!(saw_protostar, "expected interactive Protostar remnants");
        assert!(
            post_collision_frames >= 200,
            "expected 200 smooth post-collision frames, got {post_collision_frames}"
        );
        for b in rt.bodies() {
            assert!(
                b.position.x.is_finite() && b.position.y.is_finite() && b.position.z.is_finite()
            );
        }
    }

    #[test]
    fn black_hole_dropped_in_solar_system_pulls_sun_and_captures_it() {
        let mut rt = SimRuntime::new(ScenarioKind::BlankCosmos);
        let sun_id = rt.add_preset_body(BodyKind::Sun, Vec3::ZERO, Vec3::ZERO);
        let bh_id =
            rt.add_body_auto_orbit(BodyKind::BlackHole, Vec3::new(1.2, 0.0, 0.0), false, true);

        let bh_init = rt.bodies().iter().find(|b| b.id == bh_id).unwrap();
        let sun_init = rt.bodies().iter().find(|b| b.id == sun_id).unwrap();
        // Heavy 10 M_sun intruder must drop at rest and never kick the Sun sideways.
        assert!(bh_init.velocity.norm() < 1e-12);
        assert!(sun_init.velocity.norm() < 1e-12);

        let mut captured = false;
        for _ in 0..60 {
            rt.step(2.0);
            if rt.body_count() == 1 {
                captured = true;
                break;
            }
        }
        assert!(
            captured,
            "expected Black Hole to pull in and tidally capture the Sun"
        );
        assert_eq!(rt.bodies()[0].kind, BodyKind::BlackHole);
        assert!((rt.bodies()[0].mass - 11.0).abs() < 1e-12);
    }

    #[test]
    fn our_solar_system_contains_all_eight_planets_and_moon_stably() {
        let mut rt = SimRuntime::new(ScenarioKind::OurSolarSystem);
        assert_eq!(rt.body_count(), 15);
        for kind in [
            BodyKind::Sun,
            BodyKind::Mercury,
            BodyKind::Venus,
            BodyKind::Earth,
            BodyKind::Moon,
            BodyKind::Mars,
            BodyKind::Jupiter,
            BodyKind::Io,
            BodyKind::Europa,
            BodyKind::Ganymede,
            BodyKind::Callisto,
            BodyKind::Saturn,
            BodyKind::Titan,
            BodyKind::Uranus,
            BodyKind::Neptune,
        ] {
            assert!(
                rt.bodies().iter().any(|b| b.kind == kind),
                "missing solar system body: {kind:?}"
            );
        }
        for _ in 0..36 {
            rt.step(10.0);
        }
        rt.sync_render_buffers(Vec3::ZERO);
        assert_eq!(rt.body_count(), 15);
        let rel_drift = rt.diagnostics_f64()[14].abs();
        assert!(
            rel_drift < 1e-6,
            "expected tight energy conservation across 1 year, got {rel_drift}"
        );
    }

    #[test]
    fn colliding_galaxies_spawns_spiral_disks_and_steps_cleanly() {
        let mut rt = SimRuntime::new(ScenarioKind::BlankCosmos);
        rt.set_max_particles(10_000);
        rt.load_scenario(ScenarioKind::CollidingGalaxies);
        assert_eq!(rt.body_count(), 2);
        assert_eq!(rt.particle_count(), 10_000);
        rt.step(1.0);
        rt.sync_render_buffers(Vec3::ZERO);
        assert!(rt.particles_f32().iter().all(|v| v.is_finite()));
    }

    #[test]
    fn solar_system_400_days_half_day_frames_never_stalls() {
        let mut rt = SimRuntime::new(ScenarioKind::OurSolarSystem);
        rt.set_max_particles(0);
        for step_idx in 0..800 {
            rt.step_bounded(0.5, 64);
            assert!(
                rt.last_substeps() <= 32,
                "frame {step_idx} at day {:.4} used {} substeps (expected <= 32)",
                rt.time_days(),
                rt.last_substeps()
            );
        }
        assert!(
            (rt.time_days() - 400.0).abs() < 1e-9,
            "expected time_days == 400.0, got {}",
            rt.time_days()
        );
        rt.sync_render_buffers(Vec3::ZERO);
        let rel_drift = rt.diagnostics_f64()[14].abs();
        assert!(
            rel_drift < 1e-8,
            "expected relative energy drift < 1e-8 across 400 days, got {rel_drift}"
        );
    }

    #[test]
    fn jupiter_io_at_outer_radii_never_stalls() {
        use gravitation_core::units::{km_to_au, G};
        let r_io = km_to_au(421_700.0);
        for r_jup in [4.1_f64, 5.2_f64, 10.0_f64] {
            let mut rt = SimRuntime::new(ScenarioKind::BlankCosmos);
            rt.set_max_particles(0);
            rt.add_preset_body(BodyKind::Sun, Vec3::ZERO, Vec3::ZERO);
            let jup_id =
                rt.add_body_auto_orbit(BodyKind::Jupiter, Vec3::new(r_jup, 0.0, 0.0), false, false);
            let jup = rt.bodies().iter().find(|b| b.id == jup_id).unwrap().clone();
            let v_io = (G * jup.mass / r_io).sqrt();
            rt.add_preset_body(
                BodyKind::Io,
                jup.position + Vec3::new(0.0, r_io, 0.0),
                jup.velocity + Vec3::new(-v_io, 0.0, 0.0),
            );
            for step_idx in 0..60 {
                rt.step_bounded(0.5, 64);
                assert!(
                    rt.last_substeps() <= 32,
                    "r_jup={r_jup} frame {step_idx} at day {:.4} used {} substeps",
                    rt.time_days(),
                    rt.last_substeps()
                );
            }
            assert!(
                (rt.time_days() - 30.0).abs() < 1e-9,
                "r_jup={r_jup} expected time_days == 30.0, got {}",
                rt.time_days()
            );
            rt.sync_render_buffers(Vec3::ZERO);
            let rel_drift = rt.diagnostics_f64()[14].abs();
            assert!(
                rel_drift < 1e-8,
                "r_jup={r_jup} expected energy drift < 1e-8, got {rel_drift}"
            );
        }
    }
}
