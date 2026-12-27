//! Interactive cosmic challenges tracker shared by Windows, Linux/Crostini, and Android native apps.

use std::collections::HashSet;

use gravitation_core::units::{au_to_km, G};
use gravitation_core::{Body, BodyKind, SimEvent, Vec3};

const GOLDILOCKS_MIN_K: f64 = 273.0;
const GOLDILOCKS_MAX_K: f64 = 373.0;
const GOLDILOCKS_TARGET_DAYS: f64 = 365.0;
const BLACK_HOLE_MASS_TARGET_SOLAR: f64 = 25.0;
const BINARY_DANCE_TARGET_DAYS: f64 = 180.0;
const CLOSE_FLYBY_TARGET_KM: f64 = 1_000_000.0;
const DILATION_THRESHOLD: f64 = 0.99;
const GW_STRAIN_THRESHOLD: f64 = 1e-6;

/// Stable identifiers for all 5 interactive cosmic challenges.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum ChallengeId {
    GoldilocksArchitect,
    BirthABlackHole,
    BinaryDance,
    CloseFlyby,
    EinsteinWitness,
}

impl ChallengeId {
    pub const ALL: [Self; 5] = [
        Self::GoldilocksArchitect,
        Self::BirthABlackHole,
        Self::BinaryDance,
        Self::CloseFlyby,
        Self::EinsteinWitness,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::GoldilocksArchitect => "goldilocks-architect",
            Self::BirthABlackHole => "birth-a-black-hole",
            Self::BinaryDance => "binary-dance",
            Self::CloseFlyby => "close-flyby",
            Self::EinsteinWitness => "einstein-witness",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "goldilocks-architect" => Some(Self::GoldilocksArchitect),
            "birth-a-black-hole" => Some(Self::BirthABlackHole),
            "binary-dance" => Some(Self::BinaryDance),
            "close-flyby" => Some(Self::CloseFlyby),
            "einstein-witness" => Some(Self::EinsteinWitness),
            _ => None,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::GoldilocksArchitect => "Goldilocks Architect",
            Self::BirthABlackHole => "Birth a Black Hole",
            Self::BinaryDance => "Binary Dance",
            Self::CloseFlyby => "Close Flyby",
            Self::EinsteinWitness => "Einstein Witness",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::GoldilocksArchitect => {
                "Keep an Earth-like world in the liquid-water zone (273–373 K) for 1 full year (365 days)."
            }
            Self::BirthABlackHole => {
                "Trigger stellar collapse into a Black Hole or grow one past 25 M☉."
            }
            Self::BinaryDance => {
                "Keep two stars in a mutually bound orbit for 180 simulated days without colliding."
            }
            Self::CloseFlyby => {
                "Pilot Spaceship Cockpit mode within 1,000,000 km of Saturn or any planet."
            }
            Self::EinsteinWitness => {
                "Observe strong relativity: proper-time rate < 0.99 or GW strain > 1e-6."
            }
        }
    }
}

/// Live habitability band for the Goldilocks Architect climate meter.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum GoldilocksZoneState {
    #[default]
    None,
    TooCold,
    JustRight,
    TooHot,
}

/// Progress snapshot for a single challenge.
#[derive(Debug, Clone)]
pub struct ChallengeStatus {
    pub id: ChallengeId,
    pub completed: bool,
    pub progress: f32,
    pub status_text: String,
}

/// Full HUD-ready snapshot of all 5 challenges and live Earth climate state.
#[derive(Debug, Clone)]
pub struct ChallengeSnapshot {
    pub statuses: [ChallengeStatus; 5],
    pub completed_count: usize,
    pub earth_temp_k: Option<f64>,
    pub goldilocks_state: GoldilocksZoneState,
}

impl Default for ChallengeSnapshot {
    fn default() -> Self {
        ChallengeTracker::new().snapshot()
    }
}

/// Tracks challenge completion, transient streaks, and live Goldilocks zone metrics.
#[derive(Debug, Clone)]
pub struct ChallengeTracker {
    completed: HashSet<ChallengeId>,
    goldilocks_days: f64,
    binary_dance_days: f64,
    max_black_hole_mass_solar: f64,
    nearest_planet_flyby_km: Option<f64>,
    min_proper_time_rate: f64,
    max_gw_strain: f64,
    earth_temp_k: Option<f64>,
    goldilocks_state: GoldilocksZoneState,
}

impl Default for ChallengeTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl ChallengeTracker {
    pub fn new() -> Self {
        Self {
            completed: HashSet::new(),
            goldilocks_days: 0.0,
            binary_dance_days: 0.0,
            max_black_hole_mass_solar: 0.0,
            nearest_planet_flyby_km: None,
            min_proper_time_rate: 1.0,
            max_gw_strain: 0.0,
            earth_temp_k: None,
            goldilocks_state: GoldilocksZoneState::None,
        }
    }

    pub fn load_completed_keys(&mut self, keys: &[String]) {
        self.completed.clear();
        for key in keys {
            if let Some(id) = ChallengeId::from_key(key) {
                self.completed.insert(id);
            }
        }
    }

    pub fn completed_keys(&self) -> Vec<String> {
        ChallengeId::ALL
            .iter()
            .copied()
            .filter(|id| self.completed.contains(id))
            .map(|id| id.key().to_owned())
            .collect()
    }

    pub fn on_scenario_reset(&mut self) {
        self.goldilocks_days = 0.0;
        self.binary_dance_days = 0.0;
        self.max_black_hole_mass_solar = 0.0;
        self.nearest_planet_flyby_km = None;
        self.min_proper_time_rate = 1.0;
        self.max_gw_strain = 0.0;
        self.earth_temp_k = None;
        self.goldilocks_state = GoldilocksZoneState::None;
    }

    pub fn reset_progress(&mut self) {
        self.completed.clear();
        self.on_scenario_reset();
    }

    pub fn update(
        &mut self,
        bodies: &[Body],
        events: &[SimEvent],
        dt_days: f64,
        gw_strain: f64,
        spaceship_active: bool,
        spaceship_pos: Vec3,
    ) -> Vec<ChallengeId> {
        let mut unlocked = Vec::new();
        let safe_dt = if dt_days.is_finite() && dt_days > 0.0 {
            dt_days
        } else {
            0.0
        };

        // 1. Goldilocks Architect + live Earth climate gauge.
        let mut best_earth_temp: Option<f64> = None;
        let mut best_band_dist = f64::INFINITY;
        let mut any_habitable = false;
        for body in bodies {
            if body.kind != BodyKind::Earth || !body.effective_temp_k.is_finite() {
                continue;
            }
            let temp = body.effective_temp_k;
            let band_dist = if temp < GOLDILOCKS_MIN_K {
                GOLDILOCKS_MIN_K - temp
            } else if temp > GOLDILOCKS_MAX_K {
                temp - GOLDILOCKS_MAX_K
            } else {
                0.0
            };
            if band_dist < best_band_dist {
                best_band_dist = band_dist;
                best_earth_temp = Some(temp);
            }
            if band_dist == 0.0 {
                any_habitable = true;
            }
        }
        self.earth_temp_k = best_earth_temp;
        self.goldilocks_state = match best_earth_temp {
            None => GoldilocksZoneState::None,
            Some(t) if t < GOLDILOCKS_MIN_K => GoldilocksZoneState::TooCold,
            Some(t) if t <= GOLDILOCKS_MAX_K => GoldilocksZoneState::JustRight,
            Some(_) => GoldilocksZoneState::TooHot,
        };

        if !self.completed.contains(&ChallengeId::GoldilocksArchitect) {
            if any_habitable {
                self.goldilocks_days += safe_dt;
                if self.goldilocks_days >= GOLDILOCKS_TARGET_DAYS {
                    self.completed.insert(ChallengeId::GoldilocksArchitect);
                    unlocked.push(ChallengeId::GoldilocksArchitect);
                }
            } else {
                self.goldilocks_days = 0.0;
            }
        }

        // 2. Birth a Black Hole.
        let bh_mass_now = bodies
            .iter()
            .filter(|b| b.kind == BodyKind::BlackHole && b.mass.is_finite())
            .map(|b| b.mass)
            .fold(0.0_f64, f64::max);
        self.max_black_hole_mass_solar = self.max_black_hole_mass_solar.max(bh_mass_now);
        let evolved_to_bh = events.iter().any(|ev| {
            matches!(
                ev,
                SimEvent::StellarEvolution {
                    to_kind: BodyKind::BlackHole,
                    ..
                }
            )
        });
        if !self.completed.contains(&ChallengeId::BirthABlackHole)
            && (evolved_to_bh || self.max_black_hole_mass_solar >= BLACK_HOLE_MASS_TARGET_SOLAR)
        {
            self.completed.insert(ChallengeId::BirthABlackHole);
            unlocked.push(ChallengeId::BirthABlackHole);
        }

        // 3. Binary Dance.
        let had_merger = events
            .iter()
            .any(|ev| matches!(ev, SimEvent::Merger { .. }));
        if !self.completed.contains(&ChallengeId::BinaryDance) {
            if !had_merger && has_bound_stellar_pair(bodies) {
                self.binary_dance_days += safe_dt;
                if self.binary_dance_days >= BINARY_DANCE_TARGET_DAYS {
                    self.completed.insert(ChallengeId::BinaryDance);
                    unlocked.push(ChallengeId::BinaryDance);
                }
            } else {
                self.binary_dance_days = 0.0;
            }
        }

        // 4. Close Flyby (Spaceship mode only).
        if spaceship_active {
            let min_planet_km = bodies
                .iter()
                .filter(|b| is_planet_kind(b.kind))
                .map(|b| au_to_km(b.position.distance(spaceship_pos)))
                .filter(|d| d.is_finite())
                .fold(f64::INFINITY, f64::min);
            if min_planet_km.is_finite() {
                self.nearest_planet_flyby_km = Some(
                    self.nearest_planet_flyby_km
                        .map_or(min_planet_km, |prev| prev.min(min_planet_km)),
                );
                if !self.completed.contains(&ChallengeId::CloseFlyby)
                    && min_planet_km <= CLOSE_FLYBY_TARGET_KM
                {
                    self.completed.insert(ChallengeId::CloseFlyby);
                    unlocked.push(ChallengeId::CloseFlyby);
                }
            }
        }

        // 5. Einstein Witness.
        let lowest_rate_now = bodies
            .iter()
            .map(|b| b.proper_time_rate)
            .filter(|r| r.is_finite())
            .fold(1.0_f64, f64::min);
        self.min_proper_time_rate = self.min_proper_time_rate.min(lowest_rate_now);
        let safe_gw = if gw_strain.is_finite() {
            gw_strain.max(0.0)
        } else {
            0.0
        };
        self.max_gw_strain = self.max_gw_strain.max(safe_gw);
        if !self.completed.contains(&ChallengeId::EinsteinWitness)
            && (lowest_rate_now < DILATION_THRESHOLD || safe_gw > GW_STRAIN_THRESHOLD)
        {
            self.completed.insert(ChallengeId::EinsteinWitness);
            unlocked.push(ChallengeId::EinsteinWitness);
        }

        unlocked
    }

    pub fn snapshot(&self) -> ChallengeSnapshot {
        let statuses = ChallengeId::ALL.map(|id| self.status_for(id));
        ChallengeSnapshot {
            statuses,
            completed_count: self.completed.len(),
            earth_temp_k: self.earth_temp_k,
            goldilocks_state: self.goldilocks_state,
        }
    }

    fn status_for(&self, id: ChallengeId) -> ChallengeStatus {
        if self.completed.contains(&id) {
            return ChallengeStatus {
                id,
                completed: true,
                progress: 1.0,
                status_text: "Completed".to_owned(),
            };
        }
        match id {
            ChallengeId::GoldilocksArchitect => {
                let days = self.goldilocks_days.min(GOLDILOCKS_TARGET_DAYS);
                ChallengeStatus {
                    id,
                    completed: false,
                    progress: clamp01(days / GOLDILOCKS_TARGET_DAYS),
                    status_text: format!("{days:.0} / {GOLDILOCKS_TARGET_DAYS:.0} d"),
                }
            }
            ChallengeId::BirthABlackHole => {
                let mass = self
                    .max_black_hole_mass_solar
                    .min(BLACK_HOLE_MASS_TARGET_SOLAR);
                let status_text = if mass > 0.0 {
                    format!("{mass:.1} / {BLACK_HOLE_MASS_TARGET_SOLAR:.0} M☉")
                } else {
                    "No black hole yet".to_owned()
                };
                ChallengeStatus {
                    id,
                    completed: false,
                    progress: clamp01(mass / BLACK_HOLE_MASS_TARGET_SOLAR),
                    status_text,
                }
            }
            ChallengeId::BinaryDance => {
                let days = self.binary_dance_days.min(BINARY_DANCE_TARGET_DAYS);
                ChallengeStatus {
                    id,
                    completed: false,
                    progress: clamp01(days / BINARY_DANCE_TARGET_DAYS),
                    status_text: format!("{days:.0} / {BINARY_DANCE_TARGET_DAYS:.0} d"),
                }
            }
            ChallengeId::CloseFlyby => {
                if let Some(km) = self.nearest_planet_flyby_km {
                    ChallengeStatus {
                        id,
                        completed: false,
                        progress: clamp01(CLOSE_FLYBY_TARGET_KM / km.max(1.0)),
                        status_text: format!("Closest: {:.2}M km", km / 1e6),
                    }
                } else {
                    ChallengeStatus {
                        id,
                        completed: false,
                        progress: 0.0,
                        status_text: "Enter Spaceship mode".to_owned(),
                    }
                }
            }
            ChallengeId::EinsteinWitness => {
                let dilation_p = clamp01((1.0 - self.min_proper_time_rate) / 0.01);
                let gw_p = clamp01(self.max_gw_strain / GW_STRAIN_THRESHOLD);
                ChallengeStatus {
                    id,
                    completed: false,
                    progress: dilation_p.max(gw_p),
                    status_text: format!(
                        "dτ/dt {:.4} · h {:.1e}",
                        self.min_proper_time_rate, self.max_gw_strain
                    ),
                }
            }
        }
    }
}

fn is_star_kind(kind: BodyKind) -> bool {
    matches!(
        kind,
        BodyKind::BlueGiant
            | BodyKind::Sun
            | BodyKind::RedDwarf
            | BodyKind::WhiteDwarf
            | BodyKind::NeutronStar
            | BodyKind::Pulsar
            | BodyKind::Magnetar
            | BodyKind::BlackHole
            | BodyKind::Protostar
    )
}

fn is_planet_kind(kind: BodyKind) -> bool {
    matches!(
        kind,
        BodyKind::Mercury
            | BodyKind::Venus
            | BodyKind::Earth
            | BodyKind::Moon
            | BodyKind::Mars
            | BodyKind::Jupiter
            | BodyKind::Saturn
            | BodyKind::Uranus
            | BodyKind::Neptune
    )
}

fn has_bound_stellar_pair(bodies: &[Body]) -> bool {
    let stars: Vec<&Body> = bodies.iter().filter(|b| is_star_kind(b.kind)).collect();
    if stars.len() < 2 {
        return false;
    }
    for i in 0..stars.len() {
        for j in (i + 1)..stars.len() {
            let a = stars[i];
            let b = stars[j];
            let dist = a.position.distance(b.position);
            if dist <= 1e-12 {
                continue;
            }
            let rel_v_sq = (a.velocity - b.velocity).norm_sq();
            let specific_energy = 0.5 * rel_v_sq - (G * (a.mass + b.mass)) / dist;
            if specific_energy < 0.0 {
                return true;
            }
        }
    }
    false
}

#[allow(clippy::cast_possible_truncation)]
fn clamp01(value: f64) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    value.clamp(0.0, 1.0) as f32
}

#[cfg(test)]
mod tests {
    use gravitation_core::units::km_to_au;

    use super::*;

    #[test]
    fn key_roundtrip_covers_all_challenges() {
        for id in ChallengeId::ALL {
            assert_eq!(ChallengeId::from_key(id.key()), Some(id));
        }
        assert_eq!(ChallengeId::from_key("unknown"), None);
    }

    #[test]
    fn goldilocks_tracks_zone_and_resets_streak() {
        let mut tracker = ChallengeTracker::new();
        let mut earth = Body::from_preset(1, BodyKind::Earth, Vec3::new(1.0, 0.0, 0.0), Vec3::ZERO);

        earth.effective_temp_k = 190.0;
        tracker.update(
            std::slice::from_ref(&earth),
            &[],
            50.0,
            0.0,
            false,
            Vec3::ZERO,
        );
        assert_eq!(
            tracker.snapshot().goldilocks_state,
            GoldilocksZoneState::TooCold
        );

        earth.effective_temp_k = 290.0;
        tracker.update(
            std::slice::from_ref(&earth),
            &[],
            200.0,
            0.0,
            false,
            Vec3::ZERO,
        );
        assert_eq!(
            tracker.snapshot().goldilocks_state,
            GoldilocksZoneState::JustRight
        );

        earth.effective_temp_k = 420.0;
        tracker.update(
            std::slice::from_ref(&earth),
            &[],
            5.0,
            0.0,
            false,
            Vec3::ZERO,
        );
        assert_eq!(
            tracker.snapshot().goldilocks_state,
            GoldilocksZoneState::TooHot
        );
        assert_eq!(tracker.snapshot().statuses[0].progress, 0.0);

        earth.effective_temp_k = 288.0;
        let unlocked = tracker.update(&[earth], &[], 365.0, 0.0, false, Vec3::ZERO);
        assert_eq!(unlocked, vec![ChallengeId::GoldilocksArchitect]);
        assert_eq!(tracker.snapshot().completed_count, 1);
    }

    #[test]
    fn black_hole_binary_flyby_and_einstein_unlock_and_persist_keys() {
        let mut tracker = ChallengeTracker::new();

        // Birth a Black Hole via evolution event.
        let ev = SimEvent::StellarEvolution {
            body_id: 1,
            from_kind: BodyKind::BlueGiant,
            to_kind: BodyKind::BlackHole,
            mass_solar: 24.0,
            is_supernova: true,
            position: Vec3::ZERO,
        };
        assert_eq!(
            tracker.update(&[], &[ev], 0.0, 0.0, false, Vec3::ZERO),
            vec![ChallengeId::BirthABlackHole]
        );

        // Binary Dance.
        let s1 = Body::from_preset(
            1,
            BodyKind::Sun,
            Vec3::new(-0.5, 0.0, 0.0),
            Vec3::new(0.0, 0.008, 0.0),
        );
        let s2 = Body::from_preset(
            2,
            BodyKind::RedDwarf,
            Vec3::new(0.5, 0.0, 0.0),
            Vec3::new(0.0, -0.008, 0.0),
        );
        assert_eq!(
            tracker.update(&[s1, s2], &[], 180.0, 0.0, false, Vec3::ZERO),
            vec![ChallengeId::BinaryDance]
        );

        // Close Flyby ignored in Orbit mode, unlocked in Spaceship mode.
        let saturn = Body::from_preset(3, BodyKind::Saturn, Vec3::new(9.5, 0.0, 0.0), Vec3::ZERO);
        let near = Vec3::new(9.5 + km_to_au(500_000.0), 0.0, 0.0);
        assert_eq!(
            tracker.update(std::slice::from_ref(&saturn), &[], 0.0, 0.0, false, near),
            vec![]
        );
        assert_eq!(
            tracker.update(&[saturn], &[], 0.0, 0.0, true, near),
            vec![ChallengeId::CloseFlyby]
        );

        // Einstein Witness via GW strain.
        assert_eq!(
            tracker.update(&[], &[], 0.0, 2e-6, false, Vec3::ZERO),
            vec![ChallengeId::EinsteinWitness]
        );

        let keys = tracker.completed_keys();
        assert_eq!(keys.len(), 4);
        let mut reloaded = ChallengeTracker::new();
        reloaded.load_completed_keys(&keys);
        assert_eq!(reloaded.snapshot().completed_count, 4);

        reloaded.reset_progress();
        assert_eq!(reloaded.snapshot().completed_count, 0);
    }
}
