//! Authoritative celestial body catalog and scenario descriptors shared across all targets.

use gravitation_core::{Body, BodyKind, RelativityMode, ScenarioKind};

use crate::spaceship::SpaceshipObstacle;

/// High-level visual/UI grouping for celestial objects.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum BodyCategory {
    Star,
    CompactRemnant,
    Planet,
    Moon,
    Probe,
}

/// Static display and asset metadata for a `BodyKind`.
#[derive(Debug, Copy, Clone)]
pub struct BodyCatalogEntry {
    pub kind: BodyKind,
    pub name: &'static str,
    pub short_name: &'static str,
    pub category: BodyCategory,
    pub mass_label: &'static str,
    pub radius_label: &'static str,
    pub fact_card: &'static str,
    pub accent_rgb: [f32; 3],
    pub texture_key: Option<&'static str>,
    pub has_clouds: bool,
    pub has_rings: bool,
    pub emissive_strength: f32,
    pub exhibit_radius_au: f64,
    pub dock_primary: bool,
}

/// Static preset metadata for a `ScenarioKind`.
#[derive(Debug, Copy, Clone)]
pub struct ScenarioDescriptor {
    pub kind: ScenarioKind,
    pub title: &'static str,
    pub tagline: &'static str,
    pub default_camera_distance_au: f64,
    pub default_time_warp_days_per_sec: f64,
    pub default_relativity_mode: RelativityMode,
    pub default_c_scale: f64,
}

const CATALOG_ENTRIES: [BodyCatalogEntry; 24] = [
    BodyCatalogEntry {
        kind: BodyKind::BlueGiant,
        name: "Blue Giant",
        short_name: "Blue",
        category: BodyCategory::Star,
        mass_label: "12 M☉",
        radius_label: "5.5 R☉",
        fact_card: "Luminous B-type main-sequence star dominating local spacetime curvature.",
        accent_rgb: [0.388, 0.702, 1.0],
        texture_key: None,
        has_clouds: false,
        has_rings: false,
        emissive_strength: 3.6,
        exhibit_radius_au: 0.24,
        dock_primary: true,
    },
    BodyCatalogEntry {
        kind: BodyKind::Sun,
        name: "Our Sun",
        short_name: "Sun",
        category: BodyCategory::Star,
        mass_label: "1.0 M☉",
        radius_label: "695,700 km",
        fact_card: "G2V main-sequence star powering Earth with 3.83 × 10²⁶ W of radiative flux.",
        accent_rgb: [1.0, 0.812, 0.361],
        texture_key: Some("sun"),
        has_clouds: false,
        has_rings: false,
        emissive_strength: 2.8,
        exhibit_radius_au: 0.14,
        dock_primary: true,
    },
    BodyCatalogEntry {
        kind: BodyKind::RedDwarf,
        name: "Red Dwarf",
        short_name: "Red",
        category: BodyCategory::Star,
        mass_label: "0.25 M☉",
        radius_label: "0.27 R☉",
        fact_card: "Cool convective M-type star that burns hydrogen for trillions of years.",
        accent_rgb: [1.0, 0.42, 0.29],
        texture_key: None,
        has_clouds: false,
        has_rings: false,
        emissive_strength: 1.9,
        exhibit_radius_au: 0.085,
        dock_primary: true,
    },
    BodyCatalogEntry {
        kind: BodyKind::WhiteDwarf,
        name: "White Dwarf",
        short_name: "White",
        category: BodyCategory::CompactRemnant,
        mass_label: "0.8 M☉",
        radius_label: "7,000 km",
        fact_card: "Nearly a solar mass crushed into an Earth-sized carbon-oxygen degenerate core.",
        accent_rgb: [0.863, 0.933, 1.0],
        texture_key: None,
        has_clouds: false,
        has_rings: false,
        emissive_strength: 2.4,
        exhibit_radius_au: 0.055,
        dock_primary: true,
    },
    BodyCatalogEntry {
        kind: BodyKind::Jupiter,
        name: "Jupiter",
        short_name: "Jupiter",
        category: BodyCategory::Planet,
        mass_label: "317.8 M⊕",
        radius_label: "69,911 km",
        fact_card: "Gas giant capable of dramatic slingshot gravity assists and sculpting orbits.",
        accent_rgb: [0.886, 0.663, 0.439],
        texture_key: Some("jupiter"),
        has_clouds: false,
        has_rings: false,
        emissive_strength: 0.0,
        exhibit_radius_au: 0.072,
        dock_primary: true,
    },
    BodyCatalogEntry {
        kind: BodyKind::Earth,
        name: "Earth",
        short_name: "Earth",
        category: BodyCategory::Planet,
        mass_label: "1.0 M⊕",
        radius_label: "6,371 km",
        fact_card: "Live Stefan–Boltzmann climate: freezes past ~1.7 AU, boils close to hot stars.",
        accent_rgb: [0.306, 0.659, 1.0],
        texture_key: Some("earth"),
        has_clouds: true,
        has_rings: false,
        emissive_strength: 0.0,
        exhibit_radius_au: 0.036,
        dock_primary: true,
    },
    BodyCatalogEntry {
        kind: BodyKind::Moon,
        name: "The Moon",
        short_name: "Moon",
        category: BodyCategory::Moon,
        mass_label: "0.0123 M⊕",
        radius_label: "1,737 km",
        fact_card:
            "Drops cleanly into Earth’s Hill sphere using co-moving hierarchical auto-orbit.",
        accent_rgb: [0.784, 0.808, 0.847],
        texture_key: Some("moon"),
        has_clouds: false,
        has_rings: false,
        emissive_strength: 0.0,
        exhibit_radius_au: 0.018,
        dock_primary: true,
    },
    BodyCatalogEntry {
        kind: BodyKind::NeutronStar,
        name: "Neutron Star",
        short_name: "Neutron",
        category: BodyCategory::CompactRemnant,
        mass_label: "1.4 M☉",
        radius_label: "12 km",
        fact_card: "Ultra-dense remnant producing steep spacetime wells and strong time dilation.",
        accent_rgb: [0.561, 0.902, 1.0],
        texture_key: None,
        has_clouds: false,
        has_rings: false,
        emissive_strength: 3.1,
        exhibit_radius_au: 0.04,
        dock_primary: false,
    },
    BodyCatalogEntry {
        kind: BodyKind::Pulsar,
        name: "Pulsar",
        short_name: "Pulsar",
        category: BodyCategory::CompactRemnant,
        mass_label: "1.6 M☉",
        radius_label: "12 km",
        fact_card: "Rapidly spinning magnetized neutron star sweeping twin synchrotron beams.",
        accent_rgb: [0.486, 0.969, 1.0],
        texture_key: None,
        has_clouds: false,
        has_rings: false,
        emissive_strength: 3.4,
        exhibit_radius_au: 0.042,
        dock_primary: false,
    },
    BodyCatalogEntry {
        kind: BodyKind::BlackHole,
        name: "Black Hole",
        short_name: "BH",
        category: BodyCategory::CompactRemnant,
        mass_label: "10 M☉",
        radius_label: "29.5 km rₛ",
        fact_card:
            "Event horizon shadow, 1.5 rₛ photon ring, Einstein lensing, and strong GW chirps.",
        accent_rgb: [1.0, 0.616, 0.361],
        texture_key: None,
        has_clouds: false,
        has_rings: false,
        emissive_strength: 0.0,
        exhibit_radius_au: 0.068,
        dock_primary: false,
    },
    BodyCatalogEntry {
        kind: BodyKind::Mercury,
        name: "Mercury",
        short_name: "Mercury",
        category: BodyCategory::Planet,
        mass_label: "0.055 M⊕",
        radius_label: "2,440 km",
        fact_card: "Classic testbed of Einstein’s 42.98″/century 1PN perihelion precession.",
        accent_rgb: [0.722, 0.663, 0.604],
        texture_key: Some("mercury"),
        has_clouds: false,
        has_rings: false,
        emissive_strength: 0.0,
        exhibit_radius_au: 0.022,
        dock_primary: false,
    },
    BodyCatalogEntry {
        kind: BodyKind::Saturn,
        name: "Saturn",
        short_name: "Saturn",
        category: BodyCategory::Planet,
        mass_label: "95.2 M⊕",
        radius_label: "58,232 km",
        fact_card: "Ringed gas giant accompanied by live host-bound Keplerian particle rings.",
        accent_rgb: [0.91, 0.816, 0.58],
        texture_key: Some("saturn"),
        has_clouds: false,
        has_rings: true,
        emissive_strength: 0.0,
        exhibit_radius_au: 0.064,
        dock_primary: false,
    },
    BodyCatalogEntry {
        kind: BodyKind::AtomicClockProbe,
        name: "Atomic Clock",
        short_name: "Clock",
        category: BodyCategory::Probe,
        mass_label: "≈ 0 (test)",
        radius_label: "Probe",
        fact_card: "Massless probe comparing proper time τ against coordinate time t.",
        accent_rgb: [0.502, 1.0, 0.729],
        texture_key: None,
        has_clouds: false,
        has_rings: false,
        emissive_strength: 1.2,
        exhibit_radius_au: 0.015,
        dock_primary: false,
    },
    BodyCatalogEntry {
        kind: BodyKind::Magnetar,
        name: "Magnetar",
        short_name: "Magnetar",
        category: BodyCategory::CompactRemnant,
        mass_label: "1.8 M☉",
        radius_label: "12 km",
        fact_card:
            "Ultra-magnetized neutron star with 10¹⁵ G twisted dipole fields and starquake flares.",
        accent_rgb: [0.851, 0.275, 0.937],
        texture_key: None,
        has_clouds: false,
        has_rings: false,
        emissive_strength: 3.4,
        exhibit_radius_au: 0.036,
        dock_primary: false,
    },
    BodyCatalogEntry {
        kind: BodyKind::Venus,
        name: "Venus",
        short_name: "Venus",
        category: BodyCategory::Planet,
        mass_label: "0.815 M⊕",
        radius_label: "6,052 km",
        fact_card: "Runaway greenhouse world cloaked in thick sulfuric acid clouds (~735 K).",
        accent_rgb: [0.91, 0.788, 0.541],
        texture_key: Some("venus"),
        has_clouds: false,
        has_rings: false,
        emissive_strength: 0.0,
        exhibit_radius_au: 0.034,
        dock_primary: false,
    },
    BodyCatalogEntry {
        kind: BodyKind::Mars,
        name: "Mars",
        short_name: "Mars",
        category: BodyCategory::Planet,
        mass_label: "0.107 M⊕",
        radius_label: "3,390 km",
        fact_card:
            "Cold desert world streaked with iron oxide, Olympus Mons, and Valles Marineris.",
        accent_rgb: [0.878, 0.435, 0.278],
        texture_key: Some("mars"),
        has_clouds: false,
        has_rings: false,
        emissive_strength: 0.0,
        exhibit_radius_au: 0.028,
        dock_primary: false,
    },
    BodyCatalogEntry {
        kind: BodyKind::Uranus,
        name: "Uranus",
        short_name: "Uranus",
        category: BodyCategory::Planet,
        mass_label: "14.5 M⊕",
        radius_label: "25,362 km",
        fact_card: "Pale-cyan ice giant rolling sideways on a dramatic 97.8° axial tilt.",
        accent_rgb: [0.561, 0.878, 0.91],
        texture_key: Some("uranus"),
        has_clouds: false,
        has_rings: false,
        emissive_strength: 0.0,
        exhibit_radius_au: 0.052,
        dock_primary: false,
    },
    BodyCatalogEntry {
        kind: BodyKind::Neptune,
        name: "Neptune",
        short_name: "Neptune",
        category: BodyCategory::Planet,
        mass_label: "17.1 M⊕",
        radius_label: "24,622 km",
        fact_card: "Deep-azure outermost giant whipped by supersonic methane winds.",
        accent_rgb: [0.278, 0.494, 1.0],
        texture_key: Some("neptune"),
        has_clouds: false,
        has_rings: false,
        emissive_strength: 0.0,
        exhibit_radius_au: 0.051,
        dock_primary: false,
    },
    BodyCatalogEntry {
        kind: BodyKind::Io,
        name: "Io",
        short_name: "Io",
        category: BodyCategory::Moon,
        mass_label: "0.015 M⊕",
        radius_label: "1,822 km",
        fact_card: "Most volcanically active body in the Solar System, flexed by Jupiter's tides.",
        accent_rgb: [0.96, 0.84, 0.28],
        texture_key: None,
        has_clouds: false,
        has_rings: false,
        emissive_strength: 0.0,
        exhibit_radius_au: 0.019,
        dock_primary: false,
    },
    BodyCatalogEntry {
        kind: BodyKind::Europa,
        name: "Europa",
        short_name: "Europa",
        category: BodyCategory::Moon,
        mass_label: "0.008 M⊕",
        radius_label: "1,561 km",
        fact_card: "Cracked water-ice crust hiding a vast salty subsurface ocean.",
        accent_rgb: [0.84, 0.80, 0.72],
        texture_key: None,
        has_clouds: false,
        has_rings: false,
        emissive_strength: 0.0,
        exhibit_radius_au: 0.017,
        dock_primary: false,
    },
    BodyCatalogEntry {
        kind: BodyKind::Ganymede,
        name: "Ganymede",
        short_name: "Ganymede",
        category: BodyCategory::Moon,
        mass_label: "0.025 M⊕",
        radius_label: "2,634 km",
        fact_card:
            "Largest moon in the Solar System — bigger than Mercury, with its own magnetosphere.",
        accent_rgb: [0.68, 0.63, 0.57],
        texture_key: None,
        has_clouds: false,
        has_rings: false,
        emissive_strength: 0.0,
        exhibit_radius_au: 0.021,
        dock_primary: false,
    },
    BodyCatalogEntry {
        kind: BodyKind::Callisto,
        name: "Callisto",
        short_name: "Callisto",
        category: BodyCategory::Moon,
        mass_label: "0.018 M⊕",
        radius_label: "2,410 km",
        fact_card:
            "Ancient, heavily cratered icy world outside Jupiter's fiercest radiation belts.",
        accent_rgb: [0.54, 0.50, 0.45],
        texture_key: None,
        has_clouds: false,
        has_rings: false,
        emissive_strength: 0.0,
        exhibit_radius_au: 0.020,
        dock_primary: false,
    },
    BodyCatalogEntry {
        kind: BodyKind::Titan,
        name: "Titan",
        short_name: "Titan",
        category: BodyCategory::Moon,
        mass_label: "0.0225 M⊕",
        radius_label: "2,575 km",
        fact_card: "Saturn's hazy orange moon with thick nitrogen air and liquid methane lakes.",
        accent_rgb: [0.88, 0.64, 0.30],
        texture_key: None,
        has_clouds: false,
        has_rings: false,
        emissive_strength: 0.0,
        exhibit_radius_au: 0.021,
        dock_primary: false,
    },
    BodyCatalogEntry {
        kind: BodyKind::Custom,
        name: "Custom Body",
        short_name: "Custom",
        category: BodyCategory::Planet,
        mass_label: "Custom",
        radius_label: "Custom",
        fact_card: "User-defined celestial body.",
        accent_rgb: [1.0, 1.0, 1.0],
        texture_key: None,
        has_clouds: false,
        has_rings: false,
        emissive_strength: 0.0,
        exhibit_radius_au: 0.03,
        dock_primary: false,
    },
];

const SCENARIO_DESCRIPTORS: [ScenarioDescriptor; 8] = [
    ScenarioDescriptor {
        kind: ScenarioKind::OurSolarSystem,
        title: "Our Solar System",
        tagline: "All 8 planets, Earth's Moon, 4 Galilean moons, Titan & analytical rings.",
        default_camera_distance_au: 22.0,
        default_time_warp_days_per_sec: 12.0,
        default_relativity_mode: RelativityMode::PostNewtonianFull,
        default_c_scale: 1.0,
    },
    ScenarioDescriptor {
        kind: ScenarioKind::MassiveVsCompact,
        title: "Massive vs. Compact",
        tagline: "Blue Giant, Sun, Red Dwarf & White Dwarf side by side.",
        default_camera_distance_au: 8.0,
        default_time_warp_days_per_sec: 4.0,
        default_relativity_mode: RelativityMode::PostNewtonianFull,
        default_c_scale: 1.0,
    },
    ScenarioDescriptor {
        kind: ScenarioKind::BinaryPulsarInspiral,
        title: "Binary Pulsar Inspiral",
        tagline: "2.5PN gravitational-wave radiation driving orbital decay.",
        default_camera_distance_au: 0.006,
        default_time_warp_days_per_sec: 0.02,
        default_relativity_mode: RelativityMode::PostNewtonianFull,
        default_c_scale: 0.1,
    },
    ScenarioDescriptor {
        kind: ScenarioKind::JupiterGravityAssist,
        title: "Jupiter Gravity Assist",
        tagline: "Planetary slingshot redirecting an incoming probe.",
        default_camera_distance_au: 18.0,
        default_time_warp_days_per_sec: 10.0,
        default_relativity_mode: RelativityMode::PostNewtonianFull,
        default_c_scale: 1.0,
    },
    ScenarioDescriptor {
        kind: ScenarioKind::EinsteinsRelativityLab,
        title: "Einstein's Relativity Lab",
        tagline: "Black hole, pulsar, Mercury precession & atomic clock probes.",
        default_camera_distance_au: 0.25,
        default_time_warp_days_per_sec: 0.15,
        default_relativity_mode: RelativityMode::PostNewtonianFull,
        default_c_scale: 0.08,
    },
    ScenarioDescriptor {
        kind: ScenarioKind::RocheTidalShredding,
        title: "Roche Tidal Shredding",
        tagline: "Tidal disruption pulling a satellite into a glowing ring.",
        default_camera_distance_au: 0.006,
        default_time_warp_days_per_sec: 0.05,
        default_relativity_mode: RelativityMode::PostNewtonianFull,
        default_c_scale: 1.0,
    },
    ScenarioDescriptor {
        kind: ScenarioKind::CollidingGalaxies,
        title: "Colliding Galaxies",
        tagline: "Two merging spiral galaxies & 10,000+ stars driven by Barnes-Hut gravity.",
        default_camera_distance_au: 34.0,
        default_time_warp_days_per_sec: 30.0,
        default_relativity_mode: RelativityMode::PostNewtonian1PN,
        default_c_scale: 1.0,
    },
    ScenarioDescriptor {
        kind: ScenarioKind::BlankCosmos,
        title: "Blank Cosmos",
        tagline: "Empty space — spawn your own gravitational sandbox.",
        default_camera_distance_au: 18.0,
        default_time_warp_days_per_sec: 5.0,
        default_relativity_mode: RelativityMode::PostNewtonianFull,
        default_c_scale: 1.0,
    },
];

/// Look up catalog metadata for any `BodyKind`.
pub fn catalog_entry(kind: BodyKind) -> &'static BodyCatalogEntry {
    CATALOG_ENTRIES
        .iter()
        .find(|entry| entry.kind == kind)
        .unwrap_or(&CATALOG_ENTRIES[23])
}

/// All spawnable catalog entries (excludes `Custom`).
pub fn dock_catalog() -> &'static [BodyCatalogEntry] {
    &CATALOG_ENTRIES[..23]
}

/// All 8 built-in scenario descriptors.
pub fn scenario_descriptors() -> &'static [ScenarioDescriptor] {
    &SCENARIO_DESCRIPTORS
}

/// Look up descriptor metadata for any `ScenarioKind`.
pub fn scenario_descriptor(kind: ScenarioKind) -> &'static ScenarioDescriptor {
    SCENARIO_DESCRIPTORS
        .iter()
        .find(|desc| desc.kind == kind)
        .unwrap_or(&SCENARIO_DESCRIPTORS[0])
}

/// Compute Exhibit display radius in AU matching the Web renderer without altering physics.
pub fn compute_exhibit_radius_au(
    kind: BodyKind,
    physical_radius_au: f64,
    camera_distance_au: f64,
) -> f64 {
    let entry = catalog_entry(kind);
    let scale_with_zoom = (camera_distance_au / 14.0).max(1e-5);
    let min_visual =
        (entry.exhibit_radius_au * scale_with_zoom.min(3.0)).min(camera_distance_au * 0.14);
    physical_radius_au.max(min_visual)
}

/// Build spaceship collision-prevention shells and radar metadata from live simulation bodies.
pub fn build_spaceship_obstacles(
    bodies: &[Body],
    camera_distance_au: f64,
) -> Vec<SpaceshipObstacle> {
    bodies
        .iter()
        .map(|b| {
            let entry = catalog_entry(b.kind);
            let visual_radius = compute_exhibit_radius_au(b.kind, b.radius, camera_distance_au);
            let safe_radius_au = (b.radius * 2.2).max(visual_radius * 1.35);
            SpaceshipObstacle {
                id: b.id,
                name: b.name.clone(),
                short_name: entry.short_name.to_owned(),
                accent_rgb: entry.accent_rgb,
                mass_solar: b.mass,
                position: b.position,
                safe_radius_au,
            }
        })
        .collect()
}
