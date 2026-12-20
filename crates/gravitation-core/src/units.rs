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
