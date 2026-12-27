//! Numeric ABI codes shared between WebAssembly buffers, native UI, and saved state.

use gravitation_core::{BodyKind, OrbitClassification, RelativityMode, ScenarioKind};

pub fn decode_body_kind(code: u8) -> BodyKind {
    match code {
        0 => BodyKind::BlueGiant,
        1 => BodyKind::Sun,
        2 => BodyKind::RedDwarf,
        3 => BodyKind::WhiteDwarf,
        4 => BodyKind::Jupiter,
        5 => BodyKind::Earth,
        6 => BodyKind::Moon,
        7 => BodyKind::NeutronStar,
        8 => BodyKind::Pulsar,
        9 => BodyKind::BlackHole,
        10 => BodyKind::Mercury,
        11 => BodyKind::Saturn,
        12 => BodyKind::AtomicClockProbe,
        14 => BodyKind::Magnetar,
        15 => BodyKind::Venus,
        16 => BodyKind::Mars,
        17 => BodyKind::Uranus,
        18 => BodyKind::Neptune,
        19 => BodyKind::Io,
        20 => BodyKind::Europa,
        21 => BodyKind::Ganymede,
        22 => BodyKind::Callisto,
        23 => BodyKind::Titan,
        24 => BodyKind::Nebula,
        25 => BodyKind::Protostar,
        _ => BodyKind::Custom,
    }
}

pub fn encode_body_kind(kind: BodyKind) -> u8 {
    match kind {
        BodyKind::BlueGiant => 0,
        BodyKind::Sun => 1,
        BodyKind::RedDwarf => 2,
        BodyKind::WhiteDwarf => 3,
        BodyKind::Jupiter => 4,
        BodyKind::Earth => 5,
        BodyKind::Moon => 6,
        BodyKind::NeutronStar => 7,
        BodyKind::Pulsar => 8,
        BodyKind::BlackHole => 9,
        BodyKind::Mercury => 10,
        BodyKind::Saturn => 11,
        BodyKind::AtomicClockProbe => 12,
        BodyKind::Custom => 13,
        BodyKind::Magnetar => 14,
        BodyKind::Venus => 15,
        BodyKind::Mars => 16,
        BodyKind::Uranus => 17,
        BodyKind::Neptune => 18,
        BodyKind::Io => 19,
        BodyKind::Europa => 20,
        BodyKind::Ganymede => 21,
        BodyKind::Callisto => 22,
        BodyKind::Titan => 23,
        BodyKind::Nebula => 24,
        BodyKind::Protostar => 25,
    }
}

pub fn decode_relativity_mode(code: u8) -> RelativityMode {
    match code {
        0 => RelativityMode::NewtonianOnly,
        1 => RelativityMode::PostNewtonian1PN,
        _ => RelativityMode::PostNewtonianFull,
    }
}

pub fn encode_relativity_mode(mode: RelativityMode) -> u8 {
    match mode {
        RelativityMode::NewtonianOnly => 0,
        RelativityMode::PostNewtonian1PN => 1,
        RelativityMode::PostNewtonianFull => 2,
    }
}

pub fn decode_scenario_kind(code: u8) -> ScenarioKind {
    match code {
        0 => ScenarioKind::BlankCosmos,
        2 => ScenarioKind::MassiveVsCompact,
        3 => ScenarioKind::BinaryPulsarInspiral,
        4 => ScenarioKind::JupiterGravityAssist,
        5 => ScenarioKind::EinsteinsRelativityLab,
        6 => ScenarioKind::RocheTidalShredding,
        7 => ScenarioKind::CollidingGalaxies,
        _ => ScenarioKind::OurSolarSystem,
    }
}

pub fn encode_scenario_kind(kind: ScenarioKind) -> u8 {
    match kind {
        ScenarioKind::BlankCosmos => 0,
        ScenarioKind::OurSolarSystem => 1,
        ScenarioKind::MassiveVsCompact => 2,
        ScenarioKind::BinaryPulsarInspiral => 3,
        ScenarioKind::JupiterGravityAssist => 4,
        ScenarioKind::EinsteinsRelativityLab => 5,
        ScenarioKind::RocheTidalShredding => 6,
        ScenarioKind::CollidingGalaxies => 7,
    }
}

pub fn encode_orbit_classification(class: OrbitClassification) -> u8 {
    match class {
        OrbitClassification::StableCircular => 0,
        OrbitClassification::BoundEllipse => 1,
        OrbitClassification::UnstableOutsideHillSphere => 2,
        OrbitClassification::EscapeTrajectory => 3,
        OrbitClassification::CollisionCourse => 4,
        OrbitClassification::FreeSpace => 5,
    }
}
