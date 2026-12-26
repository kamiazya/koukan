//! Heat shimmer: ground warmed by the sun heats the air, and the uneven temperature (and so refractive
//! index) of the air near the ground makes light from distant objects wander in direction. The caller
//! supplies the ground properties (Bowen ratio, roughness) and the viewpoint.
//!
//! 1. Heat from the ground to the air (sensible heat H): net radiation is computed from clear-sky
//!    irradiance (Haurwitz 1945) × cloud (Kasten and Czeplak 1980). The part that enters the soil (0.1 in
//!    daytime, FAO-56) is subtracted, and the rest is split between sensible heat and evaporation by the
//!    Bowen ratio β: H = (Rn − G) β / (1 + β). Rice paddies in summer have β of 0.18 to 0.6 (0.18 from eddy
//!    covariance over a paddy in Taiwan, 0.3 to 0.6 at midday on clear days), so most of the energy goes
//!    into evaporation.
//! 2. Strength of the temperature fluctuations `C_T²`: Monin–Obukhov similarity (4.9 (1 − 6.1 z/L)^(−2/3)
//!    of Wyngaard et al. 1971 and Andreas 1988). In weak wind it approaches the free-convection value (H /
//!    ρcp)^(4/3) (T / g)^(2/3) z^(−4/3); strong wind mixes the air and weakens it. The refractive index
//!    fluctuations are `C_n² = (79e-6 P / T²)² C_T²`.
//! 3. Wander of the apparent direction (angle of arrival): for light from a point source to an eye with
//!    pupil D, `σ² = 2.91 D^(−1/3) ∫ C_n²(z(s)) (s / L)^(5/3) ds`, where s is the distance from the source,
//!    so air near the eye counts most. Below the horizon the path runs down from the eye to the ground;
//!    above it, the path rises from the eye.
//!
//! Over a paddy at midday in summer (H 100 W/m², wind 1 m/s) the wander at 1 to 5 km is about 40 to 100
//! µrad.

use crate::sky::Weather;
use koukan_util::units::{Celsius, MetersPerSecond};

/// View elevations at which the wander is computed (degrees, negative below the horizon). Interpolate
/// linearly between them.
pub const ELEVATIONS: [f32; 8] = [-1.0, -0.3, -0.12, -0.05, 0.0, 0.08, 0.3, 1.5];

/// Ground properties: Bowen ratio (sensible heat ÷ heat of evaporation), roughness length (m) and albedo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground {
    pub bowen: f32,
    pub roughness: f32,
    pub albedo: f32,
}

impl Ground {
    /// A rice paddy with a dense crop. The Bowen ratio lies between 0.18 for a paddy in Taiwan and 0.3 to
    /// 0.6 at midday on clear days; the canopy has a roughness of 0.1 m and an albedo of 0.2.
    pub const PADDY: Self = Self {
        bowen: 0.3,
        roughness: 0.1,
        albedo: 0.2,
    };
    /// Dry soil or stubble with little evaporation (a typical Bowen ratio is about 1).
    pub const DRY: Self = Self {
        bowen: 1.0,
        roughness: 0.05,
        albedo: 0.2,
    };
}

/// Viewpoint: height of the eye above ground (m), and distance to the objects above the horizon (m). Both
/// must be greater than 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    pub eye: f32,
    pub far: f32,
}

/// Heat shimmer: standard deviation of the wander (radians) at each elevation in [`ELEVATIONS`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shimmer {
    pub wander: [f32; 8],
}

impl Shimmer {
    /// The largest wander (radians).
    #[must_use]
    pub fn most(&self) -> f32 {
        self.wander.iter().copied().fold(0.0, f32::max)
    }
}

/// Coefficients of the clear-sky irradiance on a level surface (W/m² and exponent; Haurwitz 1945).
const HAURWITZ: f32 = 1098.0;
const HAURWITZ_AIR: f32 = 0.057;
/// Reduction of irradiance by cloud (Kasten and Czeplak 1980: 1 − 0.75 C^3.4).
const CLOUD_CUT: f32 = 0.75;
const CLOUD_POWER: f32 = 3.4;
/// Net longwave loss in daytime (W/m², clear sky), and its reduction with cloud.
const LONGWAVE: f32 = 100.0;
const LONGWAVE_CLOUD: f32 = 0.8;
/// Share of net radiation that enters the soil (FAO-56, hourly values in daytime).
const SOIL: f32 = 0.1;
/// Air density × specific heat at constant pressure (J/m³/K), gravity, the von Kármán constant and surface
/// pressure (hPa).
const RHO_CP: f32 = 1200.0;
const GRAVITY: f32 = 9.81;
const KARMAN: f32 = 0.4;
const PRESSURE: f32 = 1013.0;
/// Height of the wind measurement (m; reports give the wind at 10 m), and the lower limit on wind speed
/// (m/s), since convection stirs the air even in a calm.
const WIND_HEIGHT: f32 = 10.0;
const CALM: f32 = 0.5;
/// Lowest height at which fluctuations are evaluated (m). Below it the path may be inside a crop canopy,
/// where the similarity theory does not hold.
const LOWEST: f32 = 0.5;
/// Pupil diameter (m, in daylight).
const PUPIL: f32 = 0.003;
/// Number of steps along the path.
const STEPS: u16 = 64;

/// Heat from the ground to the air (W/m², never negative) for the solar elevation, cloud and rain in
/// `weather` and the ground `ground`. It is 0 in rain and when the sun is down.
#[must_use]
pub fn heat_flux(weather: &Weather, ground: Ground) -> f32 {
    if weather.rain {
        return 0.0;
    }
    let sin = weather.sun_elevation.to_radians().sin();
    if sin <= 0.0 {
        return 0.0;
    }
    let cloud = weather.cloud.get();
    let clear = HAURWITZ * sin * (-HAURWITZ_AIR / sin).exp();
    let down = clear * (1.0 - CLOUD_CUT * cloud.powf(CLOUD_POWER));
    let net = (1.0 - ground.albedo) * down - LONGWAVE * (1.0 - LONGWAVE_CLOUD * cloud);
    let available = net * (1.0 - SOIL);
    (available * ground.bowen / (1.0 + ground.bowen)).max(0.0)
}

/// Refractive index structure parameter `C_n²` (m^(−2/3)) at the height `z` (m), for the heat flux `flux`
/// (W/m²), wind at 10 m `wind` (m/s), air temperature `celsius` and roughness length `roughness` (m).
#[must_use]
pub fn cn2(z: f32, flux: f32, wind: MetersPerSecond, celsius: Celsius, roughness: f32) -> f32 {
    let wind = wind.0;
    if flux <= 0.0 {
        return 0.0;
    }
    let z = z.max(LOWEST);
    let t = celsius.0 + 273.15;
    let ustar = KARMAN * wind.max(CALM) / (WIND_HEIGHT / roughness.max(1e-3)).ln();
    let tstar = flux / (RHO_CP * ustar);
    // Obukhov length (negative means unstable)
    let obukhov = -ustar.powi(3) * t / (KARMAN * GRAVITY * flux / RHO_CP);
    let ct2 = 4.9 * tstar * tstar * z.powf(-2.0 / 3.0) * (1.0 - 6.1 * z / obukhov).powf(-2.0 / 3.0);
    let k = 79e-6 * PRESSURE / (t * t);
    k * k * ct2
}

/// Standard deviation of the wander (radians) at the view elevation `elevation` (degrees). `cn2_at` gives
/// `C_n²` by height.
fn wander_at(elevation: f32, sight: Sight, cn2_at: &impl Fn(f32) -> f32) -> f32 {
    let tan = elevation.to_radians().tan();
    // Path length: below the horizon to where the ray meets the ground, above it to the distant objects
    let length = if tan < 0.0 {
        (sight.eye / -tan).min(sight.far)
    } else {
        sight.far
    };
    // Height at the distance x from the eye (a downward ray reaches the ground at the end of the path)
    let height = |x: f32| {
        if tan < 0.0 {
            sight.eye * (1.0 - x / length)
        } else {
            sight.eye + x * tan
        }
    };
    let step = length / f32::from(STEPS);
    // Weight (s / L)^(5/3) with the distance s from the source: air near the eye counts most
    let sum: f32 = (0..STEPS)
        .map(|i| {
            let x = (f32::from(i) + 0.5) * step;
            cn2_at(height(x)) * ((length - x) / length).powf(5.0 / 3.0) * step
        })
        .sum();
    (2.91 * PUPIL.powf(-1.0 / 3.0) * sum).sqrt()
}

/// The heat shimmer over `ground` seen from `sight` in the weather `weather` (`fallback_celsius` is used if
/// the air temperature is unknown).
#[must_use]
pub fn shimmer(weather: &Weather, ground: Ground, sight: Sight, fallback_celsius: Celsius) -> Shimmer {
    let flux = heat_flux(weather, ground);
    if flux <= 0.0 {
        return Shimmer::default();
    }
    let celsius = weather.air_temp.unwrap_or(fallback_celsius);
    let at = |z: f32| cn2(z, flux, weather.wind, celsius, ground.roughness);
    Shimmer {
        wander: ELEVATIONS.map(|e| wander_at(e, sight, &at)),
    }
}
