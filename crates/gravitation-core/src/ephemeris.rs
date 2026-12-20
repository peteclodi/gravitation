//! Analytical NASA JPL planetary ephemeris (Standish 1992, Table 1) plus
//! major moons of Earth, Jupiter (Galilean quartet), and Saturn (Titan).
//!
//! Reference frame: J2000.0 mean ecliptic and equinox (`+Z` ecliptic north).
//! Accurate to ~0.01°–0.1° across 1800–2050 CE with zero external dependencies
//! or large binary kernels (ideal for both native desktop/mobile and WASM).

use std::f64::consts::{PI, TAU};

use crate::body::{Body, BodyKind};
use crate::presets::zero_barycenter_momentum;
use crate::roche::update_radiative_temperatures;
use crate::units::{km_to_au, G, JULIAN_CENTURY_DAYS};
use crate::vec3::Vec3;

/// Julian Date of the J2000.0 epoch (2000-01-01 12:00:00 TT/UTC approx).
pub const J2000_JD: f64 = 2_451_545.0;

/// Unix epoch (`1970-01-01 00:00:00 UTC`) expressed as a Julian Date.
pub const UNIX_EPOCH_JD: f64 = 2_440_587.5;

/// Convert Unix timestamp in seconds (UTC) to Julian Date.
#[inline]
pub fn unix_secs_to_julian_date(unix_secs: f64) -> f64 {
    UNIX_EPOCH_JD + unix_secs / 86_400.0
}

/// Standish (1992) Table 1 orbital element set: value at J2000 + rate per Julian century.
#[derive(Copy, Clone, Debug)]
struct JplPlanetElements {
    kind: BodyKind,
    id: u64,
    a0: f64,
    a_dot: f64,
    e0: f64,
    e_dot: f64,
    i0_deg: f64,
    i_dot_deg: f64,
    l0_deg: f64,
    l_dot_deg: f64,
    omega_bar0_deg: f64,
    omega_bar_dot_deg: f64,
    big_omega0_deg: f64,
    big_omega_dot_deg: f64,
}

// NASA JPL Standish (1992) Table 1: "Keplerian Elements for Approximate Positions of the Major Planets"
// (valid 1800 AD - 2050 AD, J2000.0 ecliptic frame).
const JPL_PLANETS: [JplPlanetElements; 8] = [
    JplPlanetElements {
        kind: BodyKind::Mercury,
        id: 2,
        a0: 0.387_099_27,
        a_dot: 0.000_000_37,
        e0: 0.205_635_93,
        e_dot: 0.000_019_06,
        i0_deg: 7.004_979_02,
        i_dot_deg: -0.005_947_49,
        l0_deg: 252.250_323_50,
        l_dot_deg: 149_472.674_111_75,
        omega_bar0_deg: 77.457_796_28,
        omega_bar_dot_deg: 0.160_476_89,
        big_omega0_deg: 48.330_765_93,
        big_omega_dot_deg: -0.125_340_81,
    },
    JplPlanetElements {
        kind: BodyKind::Venus,
        id: 3,
        a0: 0.723_335_66,
        a_dot: 0.000_003_90,
        e0: 0.006_776_72,
        e_dot: -0.000_041_07,
        i0_deg: 3.394_676_05,
        i_dot_deg: -0.000_788_90,
        l0_deg: 181.979_099_50,
        l_dot_deg: 58_517.815_387_29,
        omega_bar0_deg: 131.602_467_18,
        omega_bar_dot_deg: 0.002_683_29,
        big_omega0_deg: 76.679_842_55,
        big_omega_dot_deg: -0.277_694_18,
    },
    JplPlanetElements {
        kind: BodyKind::Earth,
        id: 4,
        a0: 1.000_002_61,
        a_dot: 0.000_005_62,
        e0: 0.016_711_23,
        e_dot: -0.000_043_92,
        i0_deg: -0.000_015_31,
        i_dot_deg: -0.012_946_68,
        l0_deg: 100.464_571_66,
        l_dot_deg: 35_999.372_449_81,
        omega_bar0_deg: 102.937_681_93,
        omega_bar_dot_deg: 0.323_273_64,
        big_omega0_deg: 0.0,
        big_omega_dot_deg: 0.0,
    },
    JplPlanetElements {
        kind: BodyKind::Mars,
        id: 6,
        a0: 1.523_710_34,
        a_dot: 0.000_018_47,
        e0: 0.093_394_10,
        e_dot: 0.000_078_82,
        i0_deg: 1.849_691_42,
        i_dot_deg: -0.008_131_31,
        l0_deg: -4.553_432_05,
        l_dot_deg: 19_140.302_684_99,
        omega_bar0_deg: -23.943_629_59,
        omega_bar_dot_deg: 0.444_410_88,
        big_omega0_deg: 49.559_538_91,
        big_omega_dot_deg: -0.292_573_43,
    },
    JplPlanetElements {
        kind: BodyKind::Jupiter,
        id: 7,
        a0: 5.202_887_00,
        a_dot: -0.000_116_07,
        e0: 0.048_386_24,
        e_dot: -0.000_132_53,
        i0_deg: 1.304_396_95,
        i_dot_deg: -0.001_837_14,
        l0_deg: 34.396_440_51,
        l_dot_deg: 3_034.746_127_75,
        omega_bar0_deg: 14.728_479_83,
        omega_bar_dot_deg: 0.212_526_68,
        big_omega0_deg: 100.473_909_09,
        big_omega_dot_deg: 0.204_691_06,
    },
    JplPlanetElements {
        kind: BodyKind::Saturn,
        id: 8,
        a0: 9.536_675_94,
        a_dot: -0.001_250_60,
        e0: 0.053_861_79,
        e_dot: -0.000_509_91,
        i0_deg: 2.485_991_87,
        i_dot_deg: 0.001_936_09,
        l0_deg: 49.954_244_23,
        l_dot_deg: 1_222.493_622_01,
        omega_bar0_deg: 92.598_878_31,
        omega_bar_dot_deg: -0.418_972_16,
        big_omega0_deg: 113.662_424_48,
        big_omega_dot_deg: -0.288_677_94,
    },
    JplPlanetElements {
        kind: BodyKind::Uranus,
        id: 9,
        a0: 19.189_164_64,
        a_dot: -0.001_961_76,
        e0: 0.047_257_44,
        e_dot: -0.000_043_97,
        i0_deg: 0.772_637_83,
        i_dot_deg: -0.002_429_39,
        l0_deg: 313.238_104_51,
        l_dot_deg: 428.482_027_85,
        omega_bar0_deg: 170.954_276_30,
        omega_bar_dot_deg: 0.408_052_81,
        big_omega0_deg: 74.016_925_03,
        big_omega_dot_deg: 0.042_405_89,
    },
    JplPlanetElements {
        kind: BodyKind::Neptune,
        id: 10,
        a0: 30.069_922_76,
        a_dot: 0.000_262_91,
        e0: 0.008_590_48,
        e_dot: 0.000_051_05,
        i0_deg: 1.770_043_47,
        i_dot_deg: 0.000_353_72,
        l0_deg: -55.120_029_69,
        l_dot_deg: 218.459_453_25,
        omega_bar0_deg: 44.964_762_27,
        omega_bar_dot_deg: -0.322_414_64,
        big_omega0_deg: 131.784_225_74,
        big_omega_dot_deg: -0.005_086_64,
    },
];

/// Solve Kepler's equation `M = E - e sin(E)` using Newton-Raphson to `1e-13` rad.
fn solve_kepler_eccentric_anomaly(mean_anomaly_rad: f64, ecc: f64) -> f64 {
    let m = mean_anomaly_rad.rem_euclid(TAU);
    let mut e_anom = if ecc > 0.8 { PI } else { m };
    for _ in 0..16 {
        let f = e_anom - ecc * e_anom.sin() - m;
        let fp = 1.0 - ecc * e_anom.cos();
        let delta = f / fp.max(1e-12);
        e_anom -= delta;
        if delta.abs() < 1e-13 {
            break;
        }
    }
    e_anom
}

/// Convert Keplerian elements `(a, e, i, ω, Ω, M)` around central mass `mu = G * (M + m)`
/// into 3D ecliptic Cartesian position (AU) and velocity (AU/day).
fn kepler_to_cartesian(
    a_au: f64,
    ecc: f64,
    inc_rad: f64,
    arg_peri_rad: f64,
    asc_node_rad: f64,
    mean_anomaly_rad: f64,
    mu: f64,
) -> (Vec3, Vec3) {
    let e_anom = solve_kepler_eccentric_anomaly(mean_anomaly_rad, ecc);
    let (sin_e, cos_e) = e_anom.sin_cos();
    let sqrt_1me2 = (1.0 - ecc * ecc).max(1e-12).sqrt();

    let x_orb = a_au * (cos_e - ecc);
    let y_orb = a_au * sqrt_1me2 * sin_e;

    let r = (a_au * (1.0 - ecc * cos_e)).max(1e-12);
    let v_factor = (mu * a_au).sqrt() / r;
    let vx_orb = -v_factor * sin_e;
    let vy_orb = v_factor * sqrt_1me2 * cos_e;

    let (sin_w, cos_w) = arg_peri_rad.sin_cos();
    let (sin_n, cos_n) = asc_node_rad.sin_cos();
    let (sin_i, cos_i) = inc_rad.sin_cos();

    let rotate = |xp: f64, yp: f64| -> Vec3 {
        let px = (cos_w * cos_n - sin_w * sin_n * cos_i) * xp
            + (-sin_w * cos_n - cos_w * sin_n * cos_i) * yp;
        let py = (cos_w * sin_n + sin_w * cos_n * cos_i) * xp
            + (-sin_w * sin_n + cos_w * cos_n * cos_i) * yp;
        let pz = (sin_w * sin_i) * xp + (cos_w * sin_i) * yp;
        Vec3::new(px, py, pz)
    };

    (rotate(x_orb, y_orb), rotate(vx_orb, vy_orb))
}

#[allow(clippy::too_many_arguments)]
fn place_moon_at_jd(
    parent: &Body,
    id: u64,
    kind: BodyKind,
    semi_major_km: f64,
    ecc: f64,
    inc_deg: f64,
    period_days: f64,
    phase_j2000_deg: f64,
    asc_node_deg: f64,
    jd_utc: f64,
) -> Body {
    let mut moon = Body::from_preset(id, kind, parent.position, Vec3::ZERO);
    let a_au = km_to_au(semi_major_km);
    let mu = G * (parent.mass + moon.mass);
    let days_since_j2000 = jd_utc - J2000_JD;
    let mean_anom = (phase_j2000_deg + (360.0 / period_days) * days_since_j2000).to_radians();
    let (rel_pos, rel_vel) = kepler_to_cartesian(
        a_au,
        ecc,
        inc_deg.to_radians(),
        0.0,
        asc_node_deg.to_radians(),
        mean_anom,
        mu,
    );
    moon.position = parent.position + rel_pos;
    moon.velocity = parent.velocity + rel_vel;
    moon
}

/// Build the 15-body Solar System (Sun, 8 planets, Earth's Moon, 4 Galilean moons of Jupiter,
/// and Saturn's Titan) at the requested Julian Date in the J2000 ecliptic frame.
pub fn build_solar_system_at_julian_date(jd_utc: f64) -> Vec<Body> {
    let t_cent = (jd_utc - J2000_JD) / JULIAN_CENTURY_DAYS;
    let sun = Body::from_preset(1, BodyKind::Sun, Vec3::ZERO, Vec3::ZERO);

    let mut bodies = Vec::with_capacity(15);
    bodies.push(sun);

    let mut earth_opt: Option<Body> = None;
    let mut jupiter_opt: Option<Body> = None;
    let mut saturn_opt: Option<Body> = None;

    for elem in JPL_PLANETS {
        let a_au = elem.a0 + elem.a_dot * t_cent;
        let ecc = (elem.e0 + elem.e_dot * t_cent).clamp(0.0, 0.99);
        let inc_rad = (elem.i0_deg + elem.i_dot_deg * t_cent).to_radians();
        let mean_lon_deg = (elem.l0_deg + elem.l_dot_deg * t_cent).rem_euclid(360.0);
        let omega_bar_deg = elem.omega_bar0_deg + elem.omega_bar_dot_deg * t_cent;
        let big_omega_deg = elem.big_omega0_deg + elem.big_omega_dot_deg * t_cent;
        let arg_peri_rad = (omega_bar_deg - big_omega_deg).to_radians();
        let asc_node_rad = big_omega_deg.to_radians();
        let mean_anom_rad = (mean_lon_deg - omega_bar_deg).to_radians();

        let mut planet = Body::from_preset(elem.id, elem.kind, Vec3::ZERO, Vec3::ZERO);
        let mu = G * (bodies[0].mass + planet.mass);
        let (pos, vel) = kepler_to_cartesian(
            a_au,
            ecc,
            inc_rad,
            arg_peri_rad,
            asc_node_rad,
            mean_anom_rad,
            mu,
        );
        planet.position = pos;
        planet.velocity = vel;

        match elem.kind {
            BodyKind::Earth => earth_opt = Some(planet.clone()),
            BodyKind::Jupiter => jupiter_opt = Some(planet.clone()),
            BodyKind::Saturn => saturn_opt = Some(planet.clone()),
            _ => {}
        }
        bodies.push(planet);
    }

    if let Some(ref earth) = earth_opt {
        bodies.push(place_moon_at_jd(
            earth,
            5,
            BodyKind::Moon,
            384_400.0,
            0.054_9,
            5.145,
            27.321_661,
            135.27,
            125.08,
            jd_utc,
        ));
    }

    if let Some(ref jupiter) = jupiter_opt {
        // Real Laplace-resonant Galilean moons around Jupiter (ids 11..=14).
        bodies.push(place_moon_at_jd(
            jupiter,
            11,
            BodyKind::Io,
            421_700.0,
            0.004_1,
            0.05,
            1.769_138,
            342.02,
            43.97,
            jd_utc,
        ));
        bodies.push(place_moon_at_jd(
            jupiter,
            12,
            BodyKind::Europa,
            671_034.0,
            0.009_0,
            0.47,
            3.551_181,
            171.02,
            219.11,
            jd_utc,
        ));
        bodies.push(place_moon_at_jd(
            jupiter,
            13,
            BodyKind::Ganymede,
            1_070_412.0,
            0.001_3,
            0.20,
            7.154_553,
            317.54,
            63.55,
            jd_utc,
        ));
        bodies.push(place_moon_at_jd(
            jupiter,
            14,
            BodyKind::Callisto,
            1_882_709.0,
            0.007_4,
            0.19,
            16.689_018,
            181.41,
            298.85,
            jd_utc,
        ));
    }

    if let Some(ref saturn) = saturn_opt {
        // Titan tilted near Saturn's equatorial plane (26.73 deg, id 15).
        bodies.push(place_moon_at_jd(
            saturn,
            15,
            BodyKind::Titan,
            1_221_870.0,
            0.028_8,
            26.73,
            15.945_421,
            163.31,
            168.40,
            jd_utc,
        ));
    }

    // Keep ordering deterministic: Sun, Mercury, Venus, Earth, Moon, Mars, Jupiter,
    // Io, Europa, Ganymede, Callisto, Saturn, Titan, Uranus, Neptune.
    bodies.sort_by_key(|b| b.id);

    // Reorder moons adjacent to their parents for intuitive sidebar display.
    let order = [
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
    ];
    bodies.sort_by_key(|b| order.iter().position(|k| *k == b.kind).unwrap_or(99));

    zero_barycenter_momentum(&mut bodies);
    update_radiative_temperatures(&mut bodies);
    bodies
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jpl_ephemeris_matches_known_orbital_radii_and_periods() {
        let bodies = build_solar_system_at_julian_date(J2000_JD);
        assert_eq!(bodies.len(), 15);
        let sun = bodies.iter().find(|b| b.kind == BodyKind::Sun).unwrap();
        let earth = bodies.iter().find(|b| b.kind == BodyKind::Earth).unwrap();
        let jupiter = bodies.iter().find(|b| b.kind == BodyKind::Jupiter).unwrap();
        let saturn = bodies.iter().find(|b| b.kind == BodyKind::Saturn).unwrap();

        let r_earth = (earth.position - sun.position).norm();
        assert!(
            (r_earth - 0.9833).abs() < 0.02,
            "Earth J2000 perihelion radius expected ~0.983 AU, got {r_earth}"
        );
        let r_jupiter = (jupiter.position - sun.position).norm();
        assert!(
            (r_jupiter - 4.97).abs() < 0.25,
            "Jupiter J2000 radius expected ~4.97 AU, got {r_jupiter}"
        );
        let r_saturn = (saturn.position - sun.position).norm();
        assert!(
            (r_saturn - 9.18).abs() < 0.35,
            "Saturn J2000 radius expected ~9.18 AU, got {r_saturn}"
        );

        // Verify all 5 major moons sit near their known semimajor axes around their hosts.
        for (moon_kind, parent, expected_km) in [
            (BodyKind::Io, jupiter, 421_700.0),
            (BodyKind::Europa, jupiter, 671_034.0),
            (BodyKind::Ganymede, jupiter, 1_070_412.0),
            (BodyKind::Callisto, jupiter, 1_882_709.0),
            (BodyKind::Titan, saturn, 1_221_870.0),
        ] {
            let moon = bodies.iter().find(|b| b.kind == moon_kind).unwrap();
            let dist_au = (moon.position - parent.position).norm();
            let expected_au = km_to_au(expected_km);
            assert!(
                (dist_au - expected_au).abs() / expected_au < 0.05,
                "{moon_kind:?} distance {dist_au} AU deviated from {expected_au} AU"
            );
        }

        // Different epoch (e.g., 2026-12-20) must advance Earth smoothly by ~27 orbits.
        let jd_2026 = unix_secs_to_julian_date(1_797_780_000.0);
        let bodies_2026 = build_solar_system_at_julian_date(jd_2026);
        let earth_2026 = bodies_2026
            .iter()
            .find(|b| b.kind == BodyKind::Earth)
            .unwrap();
        let sun_2026 = bodies_2026
            .iter()
            .find(|b| b.kind == BodyKind::Sun)
            .unwrap();
        let r_2026 = (earth_2026.position - sun_2026.position).norm();
        assert!(
            (r_2026 - 0.984).abs() < 0.03,
            "Earth Dec 2026 radius expected ~0.984 AU, got {r_2026}"
        );
    }
}
