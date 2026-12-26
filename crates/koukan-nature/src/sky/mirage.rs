//! Mirages: temperature differences in the air near the ground bend light, so that distant objects seem to
//! float (inferior mirage) or look raised and stretched (superior mirage). The caller supplies the ground
//! properties ([`crate::sky::shimmer::Ground`], or snow) and the viewpoint
//! ([`crate::sky::shimmer::Sight`]).
//!
//! 1. Temperature difference `contrast` between the ground and the air 2 m above it:
//!    - Sunlit ground or shallow water: the sensible heat flux H (`shimmer::heat_flux`, as for heat
//!      shimmer) is converted with the logarithmic Monin–Obukhov profile (ΔT = θ* / κ · ln(2 m / z0h), θ* =
//!      H / ρcp u*). On calm days the convective wind (Deardorff's w*, for a boundary layer of 1 km) is
//!      added to the wind with the gustiness form of Beljaars 1995, √(U² + (1.2 w*)²). Without it u* would
//!      approach 0 and the difference would reach tens of kelvins. Shallow water warmed by the sun is
//!      warmer than the air, so it also gives an inferior mirage.
//!    - Snow: a melting surface does not get warmer than 0 °C, so snow under warm air is colder than the
//!      air (superior mirage).
//! 2. Temperature profile: logarithmic around the 2 m value, from z0h up to 20 m, with the standard lapse
//!    rate above.
//! 3. Light paths: for each apparent elevation in [`APPARENT`], a ray from the eye is followed as far as
//!    `Sight::far`. It bends with the refractive index gradient dn/dz = −78e-6 P / T² (dT/dz + 0.0342) and
//!    the curvature of the Earth. The point it hits, on the ground or on a wall at `Sight::far`, is
//!    converted to the elevation at which a ray in standard air would show it ([`Mirage::source`]; a
//!    renderer samples the background at that elevation). In an inferior mirage, low rays bend upwards
//!    before they reach the ground and show an inverted image below distant objects.
//!
//! Sources: the conditions for mirages (difference between air and water temperature, distance, clear sky)
//! follow observations at Uto High School, Japan, and "Tenki" (Meteorological Society of Japan, 2002 and
//! 2009). The size of the shift has no source and comes from this ray tracing. The temperature profile, the
//! boundary layer depth and the single wall for distant objects are approximations.

use crate::sky::Weather;
use crate::sky::shimmer::{Ground, Sight};
use koukan_util::units::{Celsius, MetersPerSecond};

/// Apparent elevations at which the bending is computed (degrees, negative below the horizon). Interpolate
/// linearly between them. Mirages stay within about ±0.3° of the horizon, and the inverted image of an
/// inferior mirage folds over within 0.05 to 0.15° below it, so the samples are closer together there
/// (0.02°).
pub const APPARENT: [f32; 16] = [
    -0.3, -0.2, -0.16, -0.13, -0.11, -0.09, -0.07, -0.05, -0.03, -0.01, 0.01, 0.04, 0.08, 0.13, 0.2, 0.3,
];

/// A mirage: for each elevation in [`APPARENT`], the difference `shift` (degrees) to the elevation at which
/// the same object would appear in standard air (elevation to sample = apparent + shift).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mirage {
    pub shift: [f32; 16],
}

impl Mirage {
    /// The elevation to sample (degrees) for entry `i` of [`APPARENT`]. An index out of range gives 0.
    #[must_use]
    pub fn source(&self, i: usize) -> f32 {
        APPARENT.get(i).copied().unwrap_or(0.0) + self.shift.get(i).copied().unwrap_or(0.0)
    }

    /// The largest absolute shift (degrees).
    #[must_use]
    pub fn most(&self) -> f32 {
        self.shift.iter().fold(0.0, |m: f32, s| m.max(s.abs()))
    }
}

/// Air density × specific heat at constant pressure (J/m³/K), gravity, the von Kármán constant and surface
/// pressure (hPa).
const RHO_CP: f32 = 1200.0;
const GRAVITY: f32 = 9.81;
const KARMAN: f32 = 0.4;
const PRESSURE: f32 = 1013.0;
/// Height of the wind measurement (m), and the lower limit on wind speed for calm conditions (m/s).
const WIND_HEIGHT: f32 = 10.0;
const CALM: MetersPerSecond = MetersPerSecond(0.5);
/// Boundary layer depth for the convective wind (m, typical of a clear day), and the gustiness coefficient
/// (Beljaars 1995).
const MIXED_LAYER: f32 = 1000.0;
const GUSTINESS: f32 = 1.2;
/// Height of the air temperature measurement (m), and the ratio of the roughness length for heat to that
/// for momentum (typical ln(z0/z0h) ≈ 2.3).
const SCREEN: f32 = 2.0;
const HEAT_ROUGHNESS: f32 = 0.1;
/// Upper end of the logarithmic profile (m). Above it only the standard lapse rate applies.
const LAYER_TOP: f32 = 20.0;
/// Standard temperature gradient (K/m), and the density term of the refractive index in dry air (K/m;
/// adding it to dT/dz gives the index gradient).
const LAPSE: f32 = -0.0065;
const DENSITY_TERM: f32 = 0.0342;
/// Radius of the Earth (m), and the ray tracing step (m).
const EARTH: f32 = 6.371e6;
const STEP: f32 = 4.0;
/// Roughness length for heat over snow (m, 1/10 of the momentum roughness of 1 mm).
const SNOW_HEAT_ROUGHNESS: f32 = 1e-4;
/// Upper limit on the surface temperature of melting snow (°C).
const MELTING: f32 = 0.0;
/// Height of objects on the ground (crops, stubble, clods) as a multiple of the roughness length (z0 ≈ 0.13
/// h). Rays cannot go below this height because they hit the objects. The temperature profile is counted
/// from 2/3 of it (zero-plane displacement).
const CANOPY: f32 = 7.5;
const DISPLACEMENT: f32 = 2.0 / 3.0;
/// Temperature differences below this (K) are ignored, because the bending is too small to see.
const FAINT: f32 = 0.3;

/// The air layer near the ground: temperature of the ground minus the air at 2 m (K; positive means warmer
/// ground, which gives an inferior mirage), roughness length for heat (m), height of objects on the ground
/// (m), and air temperature at 2 m (°C).
#[derive(Clone, Copy, Debug, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct Layer {
    pub contrast: f32,
    pub heat_roughness: f32,
    pub canopy: f32,
    pub celsius: Celsius,
}

/// The air layer over `ground` in the weather `weather`. For snow, pass `None` as the ground and a positive
/// `snow`. `fallback_celsius` is used if the air temperature is unknown. Returns `None` when `weather.rain`
/// is set (`weather.snowing` is not checked) and when the temperature difference is too small, which
/// includes snow-free ground at night. Fog is not considered; the renderer has to fade the view by
/// visibility.
#[must_use]
pub fn layer(weather: &Weather, ground: Option<Ground>, snow: f32, fallback_celsius: Celsius) -> Option<Layer> {
    if weather.rain {
        return None;
    }
    let celsius = weather.air_temp.unwrap_or(fallback_celsius);
    let layer = match ground {
        Some(g) => Layer {
            contrast: sunlit_contrast(weather, g, celsius),
            heat_roughness: g.roughness * HEAT_ROUGHNESS,
            canopy: g.roughness * CANOPY,
            celsius,
        },
        None if snow > 0.0 => Layer {
            contrast: (MELTING - celsius.0).min(0.0),
            heat_roughness: SNOW_HEAT_ROUGHNESS,
            canopy: 0.0,
            celsius,
        },
        None => return None,
    };
    (layer.contrast.abs() >= FAINT).then_some(layer)
}

// Temperature of the sunlit ground `g` minus the air at 2 m (K; 0 if no heat arrives at night or under
// cloud)
fn sunlit_contrast(weather: &Weather, g: Ground, celsius: Celsius) -> f32 {
    let flux = crate::sky::shimmer::heat_flux(weather, g);
    if flux <= 0.0 {
        return 0.0;
    }
    let t = celsius.0 + 273.15;
    let buoyancy = GRAVITY / t * flux / RHO_CP;
    let convective = (buoyancy * MIXED_LAYER).cbrt();
    let wind = weather.wind.max(CALM).0.hypot(GUSTINESS * convective);
    let ustar = KARMAN * wind / (WIND_HEIGHT / g.roughness.max(1e-3)).ln();
    let tstar = flux / (RHO_CP * ustar);
    tstar / KARMAN * (SCREEN / (g.roughness * HEAT_ROUGHNESS)).ln()
}

// Temperature gradient (K/m) at the height `z` (m)
fn gradient(layer: &Layer, z: f32) -> f32 {
    let z0 = layer.heat_roughness.max(1e-5);
    let z = (z - layer.canopy * DISPLACEMENT).max(z0);
    if z >= LAYER_TOP {
        return LAPSE;
    }
    LAPSE - layer.contrast / (z * (SCREEN / z0).ln())
}

// Air temperature (K) at the height `z`
fn kelvin(layer: &Layer, z: f32) -> f32 {
    let z0 = layer.heat_roughness.max(1e-5);
    let z = (z - layer.canopy * DISPLACEMENT).clamp(z0, LAYER_TOP);
    let log = 1.0 - (z / z0).ln() / (SCREEN / z0).ln();
    layer.celsius.0 + 273.15 + layer.contrast * log
}

// Second derivative of the ray height above ground (1/m): Earth curvature and refractive index gradient
fn bend(layer: &Layer, z: f32) -> f32 {
    let t = kelvin(layer, z);
    1.0 / EARTH - 78e-6 * PRESSURE / (t * t) * (gradient(layer, z) + DENSITY_TERM)
}

// The same for standard air without a temperature difference (1/m)
fn standard_bend(celsius: Celsius) -> f32 {
    let t = celsius.0 + 273.15;
    1.0 / EARTH - 78e-6 * PRESSURE / (t * t) * (LAPSE + DENSITY_TERM)
}

/// Where a ray ends: on the ground, with the distance from the eye (m), or on the far wall, with the height
/// (m).
enum Hit {
    Ground(f32),
    Wall(f32),
}

fn trace(layer: &Layer, sight: Sight, apparent: f32) -> Hit {
    let mut z = sight.eye;
    let mut slope = apparent.to_radians().tan();
    let mut x = 0.0;
    while x < sight.far {
        slope += bend(layer, z) * STEP;
        let next = z + slope * STEP;
        if next <= layer.canopy {
            return Hit::Ground(x + STEP * (z - layer.canopy) / (z - next).max(f32::EPSILON));
        }
        z = next;
        x += STEP;
    }
    Hit::Wall(z)
}

// Elevation (degrees) at which a ray in standard air would show the same point
fn standard_angle(hit: &Hit, sight: Sight, layer: &Layer) -> f32 {
    let k = standard_bend(layer.celsius);
    let (along, height) = match *hit {
        Hit::Ground(d) => (d.max(STEP), layer.canopy),
        Hit::Wall(h) => (sight.far, h),
    };
    ((height - sight.eye - k * along * along / 2.0) / along)
        .atan()
        .to_degrees()
}

/// The mirage seen from the viewpoint `sight` through the air layer `layer`.
#[must_use]
pub fn mirage(layer: &Layer, sight: Sight) -> Mirage {
    Mirage {
        shift: APPARENT.map(|a| standard_angle(&trace(layer, sight, a), sight, layer) - a),
    }
}
