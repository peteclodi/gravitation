//! Astronomical unit system and physical constants.
//!
//! Internal units:
//! - Mass: Solar masses (`M_sun`)
//! - Distance: Astronomical units (`AU`)
//! - Time: Julian days (`d`)

/// Exact IAU astronomical unit in meters.
pub const AU_METERS: f64 = 1.495_978_707e11;

/// Seconds per Julian day.
pub const DAY_SECONDS: f64 = 86_400.0;

/// Days per Julian year.
pub const JULIAN_YEAR_DAYS: f64 = 365.25;

/// Days per Julian century.
pub const JULIAN_CENTURY_DAYS: f64 = 36_525.0;

/// Gaussian gravitational constant (`AU^(3/2) * M_sun^(-1/2) * day^(-1)`).
pub const GAUSSIAN_K: f64 = 0.017_202_098_95;

/// Gravitational constant in internal units (`AU^3 * M_sun^(-1) * day^(-2)`).
pub const G: f64 = GAUSSIAN_K * GAUSSIAN_K;

/// Exact speed of light in vacuum (`m / s`).
pub const C_SI: f64 = 299_792_458.0;

/// Exact speed of light in internal units (`AU / day`).
pub const C_AU_PER_DAY: f64 = C_SI * DAY_SECONDS / AU_METERS;

/// Nominal solar mass in kilograms.
pub const SOLAR_MASS_KG: f64 = 1.988_47e30;

/// Earth mass in solar masses.
pub const EARTH_MASS_SOLAR: f64 = 3.003_489_6e-6;

/// Lunar mass in solar masses.
pub const MOON_MASS_SOLAR: f64 = 3.694_303e-8;

/// Jupiter mass in solar masses.
pub const JUPITER_MASS_SOLAR: f64 = 9.547_919_15e-4;

/// Saturn mass in solar masses.
pub const SATURN_MASS_SOLAR: f64 = 2.858_859_8e-4;

/// Mercury mass in solar masses.
pub const MERCURY_MASS_SOLAR: f64 = 1.660_114e-7;

/// Venus mass in solar masses.
pub const VENUS_MASS_SOLAR: f64 = 2.447_838_3e-6;

/// Mars mass in solar masses.
pub const MARS_MASS_SOLAR: f64 = 3.227_151e-7;

/// Uranus mass in solar masses.
pub const URANUS_MASS_SOLAR: f64 = 4.366_244e-5;

/// Neptune mass in solar masses.
pub const NEPTUNE_MASS_SOLAR: f64 = 5.151_389e-5;

/// Io mass in solar masses (8.9319e22 kg).
pub const IO_MASS_SOLAR: f64 = 4.491_8e-8;

/// Europa mass in solar masses (4.7998e22 kg).
pub const EUROPA_MASS_SOLAR: f64 = 2.413_8e-8;

/// Ganymede mass in solar masses (1.4819e23 kg).
pub const GANYMEDE_MASS_SOLAR: f64 = 7.452_5e-8;

/// Callisto mass in solar masses (1.0759e23 kg).
pub const CALLISTO_MASS_SOLAR: f64 = 5.410_7e-8;

/// Titan mass in solar masses (1.3452e23 kg).
pub const TITAN_MASS_SOLAR: f64 = 6.765_0e-8;

/// Solar nominal radius in AU (695,700 km).
pub const SOLAR_RADIUS_AU: f64 = 695_700_000.0 / AU_METERS;

/// Earth mean equatorial radius in AU (6,371 km).
pub const EARTH_RADIUS_AU: f64 = 6_371_000.0 / AU_METERS;

/// Lunar mean radius in AU (1,737.4 km).
pub const MOON_RADIUS_AU: f64 = 1_737_400.0 / AU_METERS;

/// Jupiter mean radius in AU (69,911 km).
pub const JUPITER_RADIUS_AU: f64 = 69_911_000.0 / AU_METERS;

/// Saturn mean radius in AU (58,232 km).
pub const SATURN_RADIUS_AU: f64 = 58_232_000.0 / AU_METERS;

/// Mercury mean radius in AU (2,439.7 km).
pub const MERCURY_RADIUS_AU: f64 = 2_439_700.0 / AU_METERS;

/// Venus mean radius in AU (6,051.8 km).
pub const VENUS_RADIUS_AU: f64 = 6_051_800.0 / AU_METERS;

/// Mars mean radius in AU (3,389.5 km).
pub const MARS_RADIUS_AU: f64 = 3_389_500.0 / AU_METERS;

/// Uranus mean radius in AU (25,362 km).
pub const URANUS_RADIUS_AU: f64 = 25_362_000.0 / AU_METERS;

/// Neptune mean radius in AU (24,622 km).
pub const NEPTUNE_RADIUS_AU: f64 = 24_622_000.0 / AU_METERS;

/// Io mean radius in AU (1,821.6 km).
pub const IO_RADIUS_AU: f64 = 1_821_600.0 / AU_METERS;

/// Europa mean radius in AU (1,560.8 km).
pub const EUROPA_RADIUS_AU: f64 = 1_560_800.0 / AU_METERS;

/// Ganymede mean radius in AU (2,634.1 km).
pub const GANYMEDE_RADIUS_AU: f64 = 2_634_100.0 / AU_METERS;

/// Callisto mean radius in AU (2,410.3 km).
pub const CALLISTO_RADIUS_AU: f64 = 2_410_300.0 / AU_METERS;

/// Titan mean radius in AU (2,574.7 km).
pub const TITAN_RADIUS_AU: f64 = 2_574_700.0 / AU_METERS;

/// Stefan-Boltzmann constant in SI (`W * m^(-2) * K^(-4)`).
pub const STEFAN_BOLTZMANN_SI: f64 = 5.670_374_419e-8;

/// Nominal solar luminosity in watts.
pub const SOLAR_LUMINOSITY_W: f64 = 3.828e26;

/// Cosmic microwave background equilibrium floor temperature in Kelvin.
pub const CMB_TEMP_K: f64 = 2.725;

/// Convert kilometers to AU.
#[inline]
pub fn km_to_au(km: f64) -> f64 {
    km * 1_000.0 / AU_METERS
}

/// Convert AU to kilometers.
#[inline]
pub fn au_to_km(au: f64) -> f64 {
    au * AU_METERS / 1_000.0
}

/// Convert `AU / day` to `km / s`.
#[inline]
pub fn au_per_day_to_km_per_s(speed_au_per_day: f64) -> f64 {
    speed_au_per_day * AU_METERS / (DAY_SECONDS * 1_000.0)
}

/// Convert `km / s` to `AU / day`.
#[inline]
pub fn km_per_s_to_au_per_day(speed_km_per_s: f64) -> f64 {
    speed_km_per_s * 1_000.0 * DAY_SECONDS / AU_METERS
}

/// Schwarzschild radius `r_s = 2 G M / c^2` in AU.
#[inline]
pub fn schwarzschild_radius_au(mass_solar: f64, c_au_per_day: f64) -> f64 {
    2.0 * G * mass_solar / (c_au_per_day * c_au_per_day)
}

/// Radians to arcseconds conversion factor.
pub const RAD_TO_ARCSEC: f64 = 180.0 * 3_600.0 / std::f64::consts::PI;
