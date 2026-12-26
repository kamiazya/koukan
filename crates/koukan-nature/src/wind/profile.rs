//! Wind near the ground: mean speed by height (log law), turbulence intensity (Eurocode), and how far wind
//! ruffles water.

use koukan_util::units::{Meters, MetersPerSecond, Share};

/// Surface roughness (m; lawn, grass and stones; open grassland is 0.03 to 0.1), and the height at which weather
/// services report wind.
pub const ROUGHNESS: Meters = Meters(0.05);
pub const REPORT_HEIGHT: Meters = Meters(10.0);
/// Speed at which gusts move downwind, as a fraction of the mean wind speed.
pub const CARRY: f32 = 0.8;
/// Instantaneous wind speeds (m/s) at which water starts to ruffle and is fully ruffled. Fine waves appear at
/// about 1 m/s and cover much of the surface above 2 m/s.
const RUFFLE_ONSET: f32 = 0.9;
const RUFFLE_FULL: f32 = 2.4;

/// How far water is ruffled by an instantaneous wind of `speed` (m/s) just above it. Ruffled water breaks up
/// reflections.
#[must_use]
pub fn ruffle(speed: MetersPerSecond) -> Share {
    Share::smoothstep(RUFFLE_ONSET, RUFFLE_FULL, speed.0)
}

/// Mean wind speed at `height` for a wind of `u10` at 10 m. `shelter` is the fraction lost to walls, hedges or a
/// rim (clamped to 0 to 1). Heights below twice the roughness count as that height.
#[must_use]
pub fn mean_at(u10: MetersPerSecond, height: Meters, shelter: f32) -> MetersPerSecond {
    let z = height.max(ROUGHNESS * 2.0);
    u10 * (z / ROUGHNESS).ln() / (REPORT_HEIGHT / ROUGHNESS).ln() * (1.0 - shelter.clamp(0.0, 1.0))
}

/// Lowest height at which turbulence intensity is evaluated (the Eurocode minimum height, 2 m for terrain
/// category II with roughness 0.05 m), and the upper limit of the intensity.
pub const LOWEST: Meters = Meters(2.0);
const MOST_TURBULENT: f32 = 0.6;

/// Turbulence intensity at `height` (standard deviation ÷ mean; Eurocode I(z) = 1 / ln(z / z0)).
#[must_use]
pub fn intensity(height: Meters) -> f32 {
    (1.0 / (height.max(LOWEST) / ROUGHNESS).ln()).min(MOST_TURBULENT)
}
