use crate::body::{Body, BodyKind};
use crate::ephemeris::{build_solar_system_at_julian_date, J2000_JD};
use crate::roche::update_radiative_temperatures;
use crate::units::G;
use crate::vec3::Vec3;

/// Built-in educational and showcase astrophysical scenarios.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum ScenarioKind {
    BlankCosmos,
    OurSolarSystem,
    MassiveVsCompact,
    BinaryPulsarInspiral,
    JupiterGravityAssist,
    EinsteinsRelativityLab,
    RocheTidalShredding,
    CollidingGalaxies,
}

/// Shift all bodies so the total system barycenter sits at the origin with zero net momentum.
pub fn zero_barycenter_momentum(bodies: &mut [Body]) {
    let mut total_mass = 0.0;
    let mut cm_pos = Vec3::ZERO;
    let mut cm_vel = Vec3::ZERO;

    for b in bodies.iter() {
        if b.mass > 0.0 {
            total_mass += b.mass;
            cm_pos += b.position * b.mass;
            cm_vel += b.velocity * b.mass;
        }
    }

    if total_mass <= 0.0 {
        return;
    }

    cm_pos = cm_pos / total_mass;
    cm_vel = cm_vel / total_mass;

    for b in bodies.iter_mut() {
        b.position -= cm_pos;
        b.velocity -= cm_vel;
    }
}

fn place_circular_child(parent: &Body, id: u64, kind: BodyKind, r_au: f64, angle_rad: f64) -> Body {
    let (sin_a, cos_a) = angle_rad.sin_cos();
    let offset = Vec3::new(r_au * cos_a, r_au * sin_a, 0.0);
    let tangent = Vec3::new(-sin_a, cos_a, 0.0);
    let mut child = Body::from_preset(id, kind, parent.position + offset, Vec3::ZERO);
    let v_circ = (G * (parent.mass + child.mass) / r_au).sqrt();
    child.velocity = parent.velocity + tangent * v_circ;
    child
}

/// Construct initial bodies for a built-in scenario preset.
pub fn build_scenario(kind: ScenarioKind) -> Vec<Body> {
    let mut bodies = match kind {
        ScenarioKind::BlankCosmos => Vec::new(),

        // NASA/JPL Standish (1992) J2000 ephemeris: Sun + 8 planets + Moon + 5 major moons.
        ScenarioKind::OurSolarSystem => {
            return build_solar_system_at_julian_date(J2000_JD);
        }

        ScenarioKind::MassiveVsCompact => {
            let blue_giant = Body::from_preset(
                1,
                BodyKind::BlueGiant,
                Vec3::new(-1.8, 0.0, 0.0),
                Vec3::ZERO,
            );
            let sun = Body::from_preset(2, BodyKind::Sun, Vec3::new(0.0, 0.0, 0.0), Vec3::ZERO);
            let red_dwarf =
                Body::from_preset(3, BodyKind::RedDwarf, Vec3::new(1.5, 0.0, 0.0), Vec3::ZERO);
            let white_dwarf = Body::from_preset(
                4,
                BodyKind::WhiteDwarf,
                Vec3::new(2.8, 0.0, 0.0),
                Vec3::ZERO,
            );
            let mut list = vec![blue_giant, sun, red_dwarf, white_dwarf];
            // Place in gentle wide mutual drift so they showcase wells without immediate collision.
            let mut orbiters = vec![
                place_circular_child(&list[0], 5, BodyKind::Jupiter, 0.85, 0.8),
                place_circular_child(&list[1], 6, BodyKind::Earth, 0.55, 2.1),
            ];
            list.append(&mut orbiters);
            list
        }

        ScenarioKind::BinaryPulsarInspiral => {
            let mut p1 = Body::from_preset(1, BodyKind::Pulsar, Vec3::ZERO, Vec3::ZERO);
            let mut p2 = Body::from_preset(2, BodyKind::Pulsar, Vec3::ZERO, Vec3::ZERO);
            let sep = 0.001;
            let m_tot = p1.mass + p2.mass;
            let v_rel = (G * m_tot / sep).sqrt();
            p1.position = Vec3::new(-0.5 * sep, 0.0, 0.0);
            p2.position = Vec3::new(0.5 * sep, 0.0, 0.0);
            p1.velocity = Vec3::new(0.0, -0.5 * v_rel, 0.0);
            p2.velocity = Vec3::new(0.0, 0.5 * v_rel, 0.0);
            p2.magnetic_tilt_rad = 0.85;
            vec![p1, p2]
        }

        ScenarioKind::JupiterGravityAssist => {
            let sun = Body::from_preset(1, BodyKind::Sun, Vec3::ZERO, Vec3::ZERO);
            let jupiter = place_circular_child(&sun, 2, BodyKind::Jupiter, 5.2, 0.6);
            let mut probe = Body::from_preset(
                3,
                BodyKind::AtomicClockProbe,
                Vec3::new(4.95, 1.85, 0.0),
                Vec3::new(-0.006, 0.011, 0.0),
            );
            probe.name = "Voyager Probe".to_string();
            vec![sun, jupiter, probe]
        }

        ScenarioKind::EinsteinsRelativityLab => {
            let bh = Body::from_preset(1, BodyKind::BlackHole, Vec3::ZERO, Vec3::ZERO);
            // Mercury-like eccentric test orbit showcasing strong precession around BH.
            let a = 0.05;
            let e = 0.45;
            let r_peri = a * (1.0 - e);
            let v_peri = (G * bh.mass * (1.0 + e) / r_peri).sqrt();
            let merc = Body::from_preset(
                2,
                BodyKind::Mercury,
                Vec3::new(r_peri, 0.0, 0.0),
                Vec3::new(0.0, v_peri, 0.0),
            );
            let clock_inner = place_circular_child(&bh, 3, BodyKind::AtomicClockProbe, 0.008, 1.5);
            let clock_outer = place_circular_child(&bh, 4, BodyKind::AtomicClockProbe, 0.4, 3.0);
            vec![bh, merc, clock_inner, clock_outer]
        }

        ScenarioKind::RocheTidalShredding => {
            let jupiter = Body::from_preset(1, BodyKind::Jupiter, Vec3::ZERO, Vec3::ZERO);
            let mut moon = place_circular_child(&jupiter, 2, BodyKind::Moon, 0.001_4, 0.0);
            moon.is_fluid = true;
            // Slightly elliptical inward plunge toward Jupiter's fluid Roche limit (~0.000837 AU).
            moon.velocity = moon.velocity * 0.72;
            vec![jupiter, moon]
        }

        ScenarioKind::CollidingGalaxies => {
            let mut core_a = Body::from_preset(
                1,
                BodyKind::BlackHole,
                Vec3::new(-9.5, -2.2, 0.0),
                Vec3::ZERO,
            );
            core_a.name = "Andromeda Core".to_string();
            core_a.mass = 250.0;
            core_a.radius =
                crate::units::schwarzschild_radius_au(core_a.mass, crate::units::C_AU_PER_DAY);
            core_a.velocity = Vec3::new(0.011, 0.0032, 0.0);

            let mut core_b =
                Body::from_preset(2, BodyKind::BlackHole, Vec3::new(9.5, 2.2, 0.8), Vec3::ZERO);
            core_b.name = "Milky Way Core".to_string();
            core_b.mass = 180.0;
            core_b.radius =
                crate::units::schwarzschild_radius_au(core_b.mass, crate::units::C_AU_PER_DAY);
            core_b.velocity = Vec3::new(-0.015, -0.0045, -0.001);

            vec![core_a, core_b]
        }
    };

    zero_barycenter_momentum(&mut bodies);
    update_radiative_temperatures(&mut bodies);
    bodies
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eccentricity_and_inclination_deg(body: &Body, parent: &Body) -> (f64, f64) {
        let r = body.position - parent.position;
        let v = body.velocity - parent.velocity;
        let mu = G * (parent.mass + body.mass);
        let h = r.cross(v);
        let e_vec = v.cross(h) / mu - r / r.norm();
        let e = e_vec.norm();
        let h_norm = h.norm();
        let inc_deg = (h.z / h_norm).clamp(-1.0, 1.0).acos().to_degrees();
        (e, inc_deg)
    }

    #[test]
    fn solar_system_planets_have_real_keplerian_eccentricities_and_inclinations() {
        let bodies = build_scenario(ScenarioKind::OurSolarSystem);
        let sun = bodies.iter().find(|b| b.kind == BodyKind::Sun).unwrap();
        let earth = bodies.iter().find(|b| b.kind == BodyKind::Earth).unwrap();

        let expected = [
            (BodyKind::Mercury, sun, 0.2056, 7.005),
            (BodyKind::Venus, sun, 0.0068, 3.395),
            (BodyKind::Earth, sun, 0.0167, 0.0),
            (BodyKind::Moon, earth, 0.0549, 5.145),
            (BodyKind::Mars, sun, 0.0934, 1.851),
            (BodyKind::Jupiter, sun, 0.0484, 1.305),
            (BodyKind::Saturn, sun, 0.0542, 2.484),
            (BodyKind::Uranus, sun, 0.0472, 0.770),
            (BodyKind::Neptune, sun, 0.0086, 1.769),
        ];

        for (kind, parent, exp_e, exp_i) in expected {
            let body = bodies.iter().find(|b| b.kind == kind).unwrap();
            let (e, inc_deg) = eccentricity_and_inclination_deg(body, parent);
            assert!(
                (e - exp_e).abs() < 5e-3,
                "{kind:?} eccentricity expected ~{exp_e}, got {e}"
            );
            assert!(
                (inc_deg - exp_i).abs() < 0.05,
                "{kind:?} inclination expected ~{exp_i}°, got {inc_deg}°"
            );
        }
    }
}
