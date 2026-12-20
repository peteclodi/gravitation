use crate::body::{Body, BodyKind};
use crate::roche::update_radiative_temperatures;
use crate::units::{km_to_au, G};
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

#[allow(clippy::too_many_arguments)]
fn place_keplerian_child(
    parent: &Body,
    id: u64,
    kind: BodyKind,
    semi_major_au: f64,
    eccentricity: f64,
    inclination_deg: f64,
    perihelion_angle_rad: f64,
    ascending_node_rad: f64,
) -> Body {
    let mut child = Body::from_preset(id, kind, parent.position, Vec3::ZERO);
    let r_peri = semi_major_au * (1.0 - eccentricity);
    let v_peri = (G * (parent.mass + child.mass) * (1.0 + eccentricity) / r_peri).sqrt();

    let (sin_w, cos_w) = perihelion_angle_rad.sin_cos();
    let (sin_i, cos_i) = inclination_deg.to_radians().sin_cos();
    let (sin_n, cos_n) = ascending_node_rad.sin_cos();

    let rotate = |x: f64, y: f64| -> Vec3 {
        let y_inc = y * cos_i;
        let z_inc = y * sin_i;
        Vec3::new(x * cos_n - y_inc * sin_n, x * sin_n + y_inc * cos_n, z_inc)
    };

    let rel_pos = rotate(r_peri * cos_w, r_peri * sin_w);
    let rel_vel = rotate(-v_peri * sin_w, v_peri * cos_w);
    child.position = parent.position + rel_pos;
    child.velocity = parent.velocity + rel_vel;
    child
}

/// Construct initial bodies for a built-in scenario preset.
pub fn build_scenario(kind: ScenarioKind) -> Vec<Body> {
    let mut bodies = match kind {
        ScenarioKind::BlankCosmos => Vec::new(),

        // NASA/JPL J2000 Keplerian elements (semi-major axis AU, eccentricity, inclination deg).
        ScenarioKind::OurSolarSystem => {
            let sun = Body::from_preset(1, BodyKind::Sun, Vec3::ZERO, Vec3::ZERO);
            let mercury = place_keplerian_child(
                &sun,
                2,
                BodyKind::Mercury,
                0.387_098_93,
                0.205_630_69,
                7.004_87,
                0.4,
                0.843,
            );
            let venus = place_keplerian_child(
                &sun,
                3,
                BodyKind::Venus,
                0.723_331_99,
                0.006_773_23,
                3.394_71,
                1.7,
                1.338,
            );
            let earth = place_keplerian_child(
                &sun,
                4,
                BodyKind::Earth,
                1.000_000_11,
                0.016_710_22,
                0.0,
                0.0,
                0.0,
            );
            let moon = place_keplerian_child(
                &earth,
                5,
                BodyKind::Moon,
                km_to_au(384_400.0),
                0.054_9,
                5.145,
                1.2,
                2.18,
            );
            let mars = place_keplerian_child(
                &sun,
                6,
                BodyKind::Mars,
                1.523_662_31,
                0.093_412_33,
                1.850_61,
                3.1,
                0.865,
            );
            let jupiter = place_keplerian_child(
                &sun,
                7,
                BodyKind::Jupiter,
                5.203_363_01,
                0.048_392_66,
                1.305_30,
                2.2,
                1.755,
            );
            let saturn = place_keplerian_child(
                &sun,
                8,
                BodyKind::Saturn,
                9.537_070_32,
                0.054_150_60,
                2.484_46,
                4.1,
                1.985,
            );
            let uranus = place_keplerian_child(
                &sun,
                9,
                BodyKind::Uranus,
                19.191_263_93,
                0.047_167_71,
                0.769_86,
                5.2,
                1.292,
            );
            let neptune = place_keplerian_child(
                &sun,
                10,
                BodyKind::Neptune,
                30.068_963_48,
                0.008_585_87,
                1.769_17,
                0.9,
                2.299,
            );
            vec![
                sun, mercury, venus, earth, moon, mars, jupiter, saturn, uranus, neptune,
            ]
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
