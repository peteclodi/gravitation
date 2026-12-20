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

/// Construct initial bodies for a built-in scenario preset.
pub fn build_scenario(kind: ScenarioKind) -> Vec<Body> {
    let mut bodies = match kind {
        ScenarioKind::BlankCosmos => Vec::new(),

        ScenarioKind::OurSolarSystem => {
            let sun = Body::from_preset(1, BodyKind::Sun, Vec3::ZERO, Vec3::ZERO);
            let mercury = place_circular_child(&sun, 2, BodyKind::Mercury, 0.387_098_93, 0.4);
            let venus = place_circular_child(&sun, 3, BodyKind::Venus, 0.723_332, 1.7);
            let earth = place_circular_child(&sun, 4, BodyKind::Earth, 1.0, 0.0);
            let moon = place_circular_child(&earth, 5, BodyKind::Moon, km_to_au(384_400.0), 1.2);
            let mars = place_circular_child(&sun, 6, BodyKind::Mars, 1.523_679, 3.1);
            let jupiter = place_circular_child(&sun, 7, BodyKind::Jupiter, 5.204, 2.2);
            let saturn = place_circular_child(&sun, 8, BodyKind::Saturn, 9.582, 4.1);
            let uranus = place_circular_child(&sun, 9, BodyKind::Uranus, 19.191, 5.2);
            let neptune = place_circular_child(&sun, 10, BodyKind::Neptune, 30.069, 0.9);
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
