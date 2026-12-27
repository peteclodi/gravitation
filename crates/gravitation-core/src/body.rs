use crate::units::{
    km_to_au, schwarzschild_radius_au, CALLISTO_MASS_SOLAR, CALLISTO_RADIUS_AU, C_AU_PER_DAY,
    DAY_SECONDS, EARTH_MASS_SOLAR, EARTH_RADIUS_AU, EUROPA_MASS_SOLAR, EUROPA_RADIUS_AU,
    GANYMEDE_MASS_SOLAR, GANYMEDE_RADIUS_AU, IO_MASS_SOLAR, IO_RADIUS_AU, JUPITER_MASS_SOLAR,
    JUPITER_RADIUS_AU, MARS_MASS_SOLAR, MARS_RADIUS_AU, MERCURY_MASS_SOLAR, MERCURY_RADIUS_AU,
    MOON_MASS_SOLAR, MOON_RADIUS_AU, NEPTUNE_MASS_SOLAR, NEPTUNE_RADIUS_AU, SATURN_MASS_SOLAR,
    SATURN_RADIUS_AU, SOLAR_RADIUS_AU, TITAN_MASS_SOLAR, TITAN_RADIUS_AU, URANUS_MASS_SOLAR,
    URANUS_RADIUS_AU, VENUS_MASS_SOLAR, VENUS_RADIUS_AU,
};
use crate::vec3::Vec3;

/// Astrophysical classification of a simulated body.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum BodyKind {
    BlueGiant,
    Sun,
    RedDwarf,
    WhiteDwarf,
    Jupiter,
    Earth,
    Moon,
    NeutronStar,
    Pulsar,
    BlackHole,
    Mercury,
    Saturn,
    AtomicClockProbe,
    Custom,
    Magnetar,
    Venus,
    Mars,
    Uranus,
    Neptune,
    Io,
    Europa,
    Ganymede,
    Callisto,
    Titan,
    Nebula,
    Protostar,
}

impl BodyKind {
    pub const fn default_name(self) -> &'static str {
        match self {
            Self::BlueGiant => "Blue Giant",
            Self::Sun => "Sun",
            Self::RedDwarf => "Red Dwarf",
            Self::WhiteDwarf => "White Dwarf",
            Self::Jupiter => "Jupiter",
            Self::Earth => "Earth",
            Self::Moon => "Moon",
            Self::NeutronStar => "Neutron Star",
            Self::Pulsar => "Pulsar",
            Self::BlackHole => "Black Hole",
            Self::Mercury => "Mercury",
            Self::Saturn => "Saturn",
            Self::AtomicClockProbe => "Atomic Clock Probe",
            Self::Custom => "Custom Body",
            Self::Magnetar => "Magnetar",
            Self::Venus => "Venus",
            Self::Mars => "Mars",
            Self::Uranus => "Uranus",
            Self::Neptune => "Neptune",
            Self::Io => "Io",
            Self::Europa => "Europa",
            Self::Ganymede => "Ganymede",
            Self::Callisto => "Callisto",
            Self::Titan => "Titan",
            Self::Nebula => "Nebula",
            Self::Protostar => "Protostar",
        }
    }

    pub const fn is_star(self) -> bool {
        matches!(
            self,
            Self::BlueGiant | Self::Sun | Self::RedDwarf | Self::Protostar
        )
    }

    pub const fn is_compact(self) -> bool {
        matches!(
            self,
            Self::WhiteDwarf | Self::NeutronStar | Self::Pulsar | Self::BlackHole | Self::Magnetar
        )
    }

    pub const fn is_nebula(self) -> bool {
        matches!(self, Self::Nebula)
    }
}

/// Complete physical state of a single celestial body in internal astronomical units.
#[derive(Clone, Debug, PartialEq)]
pub struct Body {
    pub id: u64,
    pub name: String,
    pub kind: BodyKind,
    /// Mass in solar masses (`M_sun`). `0.0` denotes a massless test particle/probe.
    pub mass: f64,
    /// Physical radius in `AU` (event horizon `r_s` for black holes).
    pub radius: f64,
    pub position: Vec3,
    pub velocity: Vec3,
    /// Accumulated relativistic proper time `tau` in Julian days.
    pub proper_time: f64,
    /// Instantaneous proper-time dilation factor `d(tau) / dt`.
    pub proper_time_rate: f64,
    /// Bolometric luminosity in solar luminosities (`L_sun`).
    pub luminosity_solar: f64,
    /// Surface / effective blackbody temperature in Kelvin.
    pub effective_temp_k: f64,
    /// Bond albedo `[0, 1]` used for radiative equilibrium temperature.
    pub albedo: f64,
    /// Multiplicative greenhouse factor (`1.0` for airless worlds).
    pub greenhouse_factor: f64,
    /// Sidereal spin period in Julian days (`0.0` if non-rotating).
    pub spin_period_days: f64,
    /// Unit spin axis direction.
    pub spin_axis: Vec3,
    /// Axial obliquity relative to the ecliptic plane normal (`+Z`) in radians.
    pub axial_tilt_rad: f64,
    /// Axial precession angular rate in radians per Julian day.
    pub precession_rate_rad_per_day: f64,
    /// Tilt of the magnetic dipole axis relative to spin axis in radians (pulsars).
    pub magnetic_tilt_rad: f64,
    /// Whether the body behaves as a fluid body under tidal stress (`k_R = 2.44` vs `1.26`).
    pub is_fluid: bool,
}

impl Body {
    /// Construct a body from an astrophysical preset catalog entry.
    pub fn from_preset(id: u64, kind: BodyKind, position: Vec3, velocity: Vec3) -> Self {
        let mut body = Self {
            id,
            name: kind.default_name().to_string(),
            kind,
            mass: 0.0,
            radius: km_to_au(1.0),
            position,
            velocity,
            proper_time: 0.0,
            proper_time_rate: 1.0,
            luminosity_solar: 0.0,
            effective_temp_k: 2.725,
            albedo: 0.3,
            greenhouse_factor: 1.0,
            spin_period_days: 1.0,
            spin_axis: Vec3::UNIT_Z,
            axial_tilt_rad: 0.0,
            precession_rate_rad_per_day: 0.0,
            magnetic_tilt_rad: 0.0,
            is_fluid: false,
        };

        match kind {
            BodyKind::BlueGiant => {
                body.mass = 12.0;
                body.radius = 5.5 * SOLAR_RADIUS_AU;
                body.luminosity_solar = 15_000.0;
                body.effective_temp_k = 24_000.0;
                body.spin_period_days = 1.2;
                body.is_fluid = true;
            }
            BodyKind::Sun => {
                body.mass = 1.0;
                body.radius = SOLAR_RADIUS_AU;
                body.luminosity_solar = 1.0;
                body.effective_temp_k = 5_778.0;
                body.spin_period_days = 25.4;
                body.axial_tilt_rad = 0.126_536; // 7.25 deg
                body.is_fluid = true;
            }
            BodyKind::RedDwarf => {
                body.mass = 0.25;
                body.radius = 0.27 * SOLAR_RADIUS_AU;
                body.luminosity_solar = 0.008;
                body.effective_temp_k = 3_100.0;
                body.spin_period_days = 18.0;
                body.is_fluid = true;
            }
            BodyKind::WhiteDwarf => {
                body.mass = 0.8;
                body.radius = km_to_au(7_000.0);
                body.luminosity_solar = 0.05;
                body.effective_temp_k = 25_000.0;
                body.spin_period_days = 0.05;
                body.is_fluid = false;
            }
            BodyKind::Jupiter => {
                body.mass = JUPITER_MASS_SOLAR;
                body.radius = JUPITER_RADIUS_AU;
                body.effective_temp_k = 124.0;
                body.albedo = 0.343;
                body.greenhouse_factor = 1.1;
                body.spin_period_days = 0.4135;
                body.axial_tilt_rad = 0.054_629; // 3.13 deg
                body.precession_rate_rad_per_day = -std::f64::consts::TAU / (450_000.0 * 365.25);
                body.is_fluid = true;
            }
            BodyKind::Earth => {
                body.mass = EARTH_MASS_SOLAR;
                body.radius = EARTH_RADIUS_AU;
                body.effective_temp_k = 288.0;
                body.albedo = 0.306;
                // Yields ~288.0 K equilibrium at 1.0 AU from the Sun.
                body.greenhouse_factor = 1.1325;
                body.spin_period_days = 0.997_27;
                body.axial_tilt_rad = 0.409_088; // 23.439 deg
                body.precession_rate_rad_per_day = -std::f64::consts::TAU / (25_772.0 * 365.25);
                body.is_fluid = false;
            }
            BodyKind::Moon => {
                body.mass = MOON_MASS_SOLAR;
                body.radius = MOON_RADIUS_AU;
                body.effective_temp_k = 270.0;
                body.albedo = 0.12;
                body.greenhouse_factor = 1.0;
                body.spin_period_days = 27.321_66;
                body.axial_tilt_rad = 0.116_710; // 6.687 deg
                body.precession_rate_rad_per_day = -std::f64::consts::TAU / (18.6 * 365.25);
                body.is_fluid = false;
            }
            BodyKind::NeutronStar => {
                body.mass = 1.4;
                body.radius = km_to_au(12.0);
                body.luminosity_solar = 0.001;
                body.effective_temp_k = 600_000.0;
                body.spin_period_days = 0.5 / DAY_SECONDS;
                body.is_fluid = false;
            }
            BodyKind::Pulsar => {
                body.mass = 1.6;
                body.radius = km_to_au(12.0);
                body.luminosity_solar = 0.01;
                body.effective_temp_k = 800_000.0;
                // Crab-like 33 ms pulsar period.
                body.spin_period_days = 0.033 / DAY_SECONDS;
                body.magnetic_tilt_rad = 0.55;
                body.is_fluid = false;
            }
            BodyKind::BlackHole => {
                body.mass = 10.0;
                body.radius = schwarzschild_radius_au(10.0, C_AU_PER_DAY);
                body.luminosity_solar = 0.0;
                body.effective_temp_k = 0.0;
                body.spin_period_days = 0.0;
                body.is_fluid = false;
            }
            BodyKind::Mercury => {
                body.mass = MERCURY_MASS_SOLAR;
                body.radius = MERCURY_RADIUS_AU;
                body.effective_temp_k = 440.0;
                body.albedo = 0.088;
                body.greenhouse_factor = 1.0;
                body.spin_period_days = 58.646;
                body.axial_tilt_rad = 0.000_593; // 0.034 deg
                body.is_fluid = false;
            }
            BodyKind::Saturn => {
                body.mass = SATURN_MASS_SOLAR;
                body.radius = SATURN_RADIUS_AU;
                body.effective_temp_k = 95.0;
                body.albedo = 0.342;
                body.greenhouse_factor = 1.1;
                body.spin_period_days = 0.444;
                body.axial_tilt_rad = 0.466_527; // 26.73 deg
                body.precession_rate_rad_per_day = -std::f64::consts::TAU / (1_830_000.0 * 365.25);
                body.is_fluid = true;
            }
            BodyKind::AtomicClockProbe | BodyKind::Custom => {
                body.mass = 0.0;
                body.radius = km_to_au(0.01);
                body.albedo = 0.5;
                body.greenhouse_factor = 1.0;
                body.spin_period_days = 0.0;
                body.is_fluid = false;
            }
            BodyKind::Magnetar => {
                body.mass = 1.8;
                body.radius = km_to_au(12.0);
                body.luminosity_solar = 0.004;
                body.effective_temp_k = 1_200_000.0;
                body.spin_period_days = 0.000_07;
                body.magnetic_tilt_rad = 0.55;
                body.is_fluid = false;
            }
            BodyKind::Venus => {
                body.mass = VENUS_MASS_SOLAR;
                body.radius = VENUS_RADIUS_AU;
                body.effective_temp_k = 735.0;
                body.albedo = 0.76;
                body.greenhouse_factor = 3.21;
                body.spin_period_days = -243.025;
                body.axial_tilt_rad = 3.095_516; // 177.36 deg
                body.precession_rate_rad_per_day = -std::f64::consts::TAU / (29_000.0 * 365.25);
                body.is_fluid = false;
            }
            BodyKind::Mars => {
                body.mass = MARS_MASS_SOLAR;
                body.radius = MARS_RADIUS_AU;
                body.effective_temp_k = 215.0;
                body.albedo = 0.25;
                body.greenhouse_factor = 1.02;
                body.spin_period_days = 1.025_957;
                body.axial_tilt_rad = 0.439_648; // 25.19 deg
                body.precession_rate_rad_per_day = -std::f64::consts::TAU / (175_000.0 * 365.25);
                body.is_fluid = false;
            }
            BodyKind::Uranus => {
                body.mass = URANUS_MASS_SOLAR;
                body.radius = URANUS_RADIUS_AU;
                body.effective_temp_k = 65.0;
                body.albedo = 0.30;
                body.greenhouse_factor = 1.15;
                body.spin_period_days = -0.718_33;
                body.axial_tilt_rad = 1.706_408; // 97.77 deg (rolls pole-to-pole!)
                body.precession_rate_rad_per_day = -std::f64::consts::TAU / (1_000_000.0 * 365.25);
                body.is_fluid = true;
            }
            BodyKind::Neptune => {
                body.mass = NEPTUNE_MASS_SOLAR;
                body.radius = NEPTUNE_RADIUS_AU;
                body.effective_temp_k = 55.0;
                body.albedo = 0.29;
                body.greenhouse_factor = 1.25;
                body.spin_period_days = 0.671_25;
                body.axial_tilt_rad = 0.494_277; // 28.32 deg
                body.precession_rate_rad_per_day = -std::f64::consts::TAU / (2_400_000.0 * 365.25);
                body.is_fluid = true;
            }
            BodyKind::Io => {
                body.mass = IO_MASS_SOLAR;
                body.radius = IO_RADIUS_AU;
                body.effective_temp_k = 110.0;
                body.albedo = 0.63;
                body.greenhouse_factor = 1.0;
                body.spin_period_days = 1.769_138;
                body.axial_tilt_rad = 0.000_87; // ~0.05 deg (tidally locked)
                body.is_fluid = false;
            }
            BodyKind::Europa => {
                body.mass = EUROPA_MASS_SOLAR;
                body.radius = EUROPA_RADIUS_AU;
                body.effective_temp_k = 102.0;
                body.albedo = 0.67;
                body.greenhouse_factor = 1.0;
                body.spin_period_days = 3.551_181;
                body.axial_tilt_rad = 0.001_75; // ~0.1 deg (tidally locked)
                body.is_fluid = false;
            }
            BodyKind::Ganymede => {
                body.mass = GANYMEDE_MASS_SOLAR;
                body.radius = GANYMEDE_RADIUS_AU;
                body.effective_temp_k = 110.0;
                body.albedo = 0.43;
                body.greenhouse_factor = 1.0;
                body.spin_period_days = 7.154_553;
                body.axial_tilt_rad = 0.003_49; // ~0.2 deg
                body.is_fluid = false;
            }
            BodyKind::Callisto => {
                body.mass = CALLISTO_MASS_SOLAR;
                body.radius = CALLISTO_RADIUS_AU;
                body.effective_temp_k = 134.0;
                body.albedo = 0.22;
                body.greenhouse_factor = 1.0;
                body.spin_period_days = 16.689_018;
                body.axial_tilt_rad = 0.003_49; // ~0.2 deg
                body.is_fluid = false;
            }
            BodyKind::Titan => {
                body.mass = TITAN_MASS_SOLAR;
                body.radius = TITAN_RADIUS_AU;
                body.effective_temp_k = 94.0;
                body.albedo = 0.22;
                body.greenhouse_factor = 1.18;
                body.spin_period_days = 15.945;
                body.axial_tilt_rad = 0.005_24; // ~0.3 deg relative to Saturn equator
                body.is_fluid = false;
            }
            BodyKind::Nebula => {
                body.mass = 0.15;
                body.radius = 0.06;
                body.luminosity_solar = 0.04;
                body.effective_temp_k = 10_000.0;
                body.spin_period_days = 45.0;
                body.is_fluid = true;
            }
            BodyKind::Protostar => {
                body.mass = 0.18;
                body.radius = 1.8 * SOLAR_RADIUS_AU;
                body.luminosity_solar = 0.35;
                body.effective_temp_k = 4_200.0;
                body.spin_period_days = 4.5;
                body.magnetic_tilt_rad = 0.35;
                body.is_fluid = true;
            }
        }

        body
    }

    #[inline]
    pub const fn is_star(&self) -> bool {
        self.kind.is_star()
    }

    #[inline]
    pub const fn is_compact(&self) -> bool {
        self.kind.is_compact()
    }

    #[inline]
    pub const fn is_nebula(&self) -> bool {
        self.kind.is_nebula()
    }

    /// Capture/collision radius (uses Schwarzschild ISCO `3 r_s` for black holes under scaled `c`).
    #[inline]
    pub fn effective_capture_radius(&self, c_au_per_day: f64) -> f64 {
        if self.kind == BodyKind::BlackHole {
            3.0 * schwarzschild_radius_au(self.mass, c_au_per_day)
        } else {
            self.radius
        }
    }
}
