//! Human-readable formatting helpers for astrophysical telemetry.

use egui::Color32;
use gravitation_sim::gravitation_core::units::{au_to_km, JULIAN_YEAR_DAYS};
use gravitation_sim::gravitation_core::OrbitClassification;

pub fn format_sim_time(days: f64) -> String {
    if days.abs() < JULIAN_YEAR_DAYS {
        format!("{days:.1} d")
    } else {
        format!("{:.2} yr", days / JULIAN_YEAR_DAYS)
    }
}

pub fn format_scientific(value: f64) -> String {
    if !value.is_finite() {
        return "—".to_owned();
    }
    let abs = value.abs();
    if abs == 0.0 {
        return "0".to_owned();
    }
    if (1e-3..1e4).contains(&abs) {
        format!("{value:.2}")
    } else {
        format!("{value:.2e}")
    }
}

pub fn format_distance_au(au: f64) -> String {
    if !au.is_finite() {
        return "—".to_owned();
    }
    if au >= 0.05 {
        format!("{au:.2} AU")
    } else {
        let km = au_to_km(au);
        if km >= 1.0e6 {
            format!("{:.2}M km", km / 1.0e6)
        } else if km >= 1.0e3 {
            format!("{:.0}k km", km / 1.0e3)
        } else {
            format!("{km:.0} km")
        }
    }
}

pub fn format_distance_km(km: f64) -> String {
    if !km.is_finite() {
        return "—".to_owned();
    }
    if km >= 1.0e9 {
        format!("{:.2}B km", km / 1.0e9)
    } else if km >= 1.0e6 {
        format!("{:.2}M km", km / 1.0e6)
    } else if km >= 1.0e3 {
        format!("{:.0}k km", km / 1.0e3)
    } else {
        format!("{km:.0} km")
    }
}

pub fn classify_earth_climate(temp_k: f64) -> (&'static str, Color32) {
    if temp_k < 258.0 {
        ("Frozen (Snowball)", Color32::from_rgb(138, 212, 255))
    } else if temp_k <= 325.0 {
        ("Habitable", Color32::from_rgb(77, 255, 158))
    } else if temp_k <= 373.0 {
        ("Greenhouse Hot", Color32::from_rgb(255, 209, 102))
    } else {
        ("Scorched / Boiling", Color32::from_rgb(255, 107, 74))
    }
}

pub fn format_orbit_class(class: OrbitClassification) -> (&'static str, Color32) {
    match class {
        OrbitClassification::StableCircular => ("Stable Circular", Color32::from_rgb(77, 255, 158)),
        OrbitClassification::BoundEllipse => ("Bound Ellipse", Color32::from_rgb(92, 200, 255)),
        OrbitClassification::UnstableOutsideHillSphere => {
            ("Outside Hill Sphere", Color32::from_rgb(255, 209, 102))
        }
        OrbitClassification::EscapeTrajectory => {
            ("Escape Trajectory", Color32::from_rgb(255, 159, 67))
        }
        OrbitClassification::CollisionCourse => {
            ("Collision Course", Color32::from_rgb(255, 92, 92))
        }
        OrbitClassification::FreeSpace => ("Free Space", Color32::from_rgb(200, 212, 232)),
    }
}

/// Replace Unicode astronomical symbols missing from `egui`'s default bundled font
/// (`☉`, `⊕`, `ₛ`, `≈`) so labels render crisply instead of tofu boxes.
pub fn format_egui_units(text: &str) -> String {
    text.replace("M☉", "Msun")
        .replace("R☉", "Rsun")
        .replace("M⊕", "Mearth")
        .replace("rₛ", "rs")
        .replace('≈', "~")
}
