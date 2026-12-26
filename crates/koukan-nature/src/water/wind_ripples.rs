//! Fine ripples raised by wind. When the wind just above the water exceeds about 1 m/s (about 2 m/s at the 10 m
//! reporting height), short capillary waves of 1 to 4 cm appear and break up reflections and glitter. Under a
//! gust, only the patch that the gust touches gets denser ripples (a cat's paw).
//!
//! The slope comes from `water::wind_sea::capillary_variance` (the open-sea measurements of Cox and Munk, reduced
//! for short fetch), given the wind that remains after shelter. Small garden waters are calm mainly because
//! walls, trees and the rim shelter them, not because the fetch is short.

use crate::water::wind_sea;
use crate::wind as gust;
use koukan_util::units::{Meters, MetersPerSecond, Seconds};

/// Wavelengths of the drawn ripples (m), and their speed (m/s): about the minimum speed of surface waves on
/// water, 0.23 m/s at a wavelength of 1.7 cm.
pub const WAVELENGTHS: [f32; 6] = [0.013, 0.021, 0.017, 0.031, 0.024, 0.042];
pub const RIPPLE_SPEED: f32 = 0.23;
/// Upper limit on the frequency at which ripples are drawn (cycles per second). A 1.3 cm wave really oscillates
/// about 18 times a second; sampled at 24 to 30 frames per second it would seem to stand still or run backwards
/// (the wagon-wheel effect). Shorter waves are slowed to this rate. A higher limit makes the fine pattern flicker
/// from frame to frame.
pub const MAX_FLICKER: f32 = 1.0;
/// Period (s) after which the clock given to the waves wraps, because large times exceed `f32` precision on the
/// GPU. The pattern jumps once at each wrap.
pub const CLOCK_WRAP: f32 = 3600.0;

/// Converts seconds since the start to the wrapped clock for the waves.
#[must_use]
pub fn clock(seconds: Seconds) -> f32 {
    let seconds = seconds.0;
    seconds.rem_euclid(CLOCK_WRAP)
}

/// How wind reaches the water: the distance it blows over the surface (m), the height above the surface at which
/// it is taken (m), and the fraction lost to shelter (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fetch {
    pub distance: Meters,
    pub height: Meters,
    pub shelter: f32,
}

/// Root mean square slope of the ripples for the wind `u10` (m/s at 10 m, including the current gust).
#[must_use]
pub fn slope(u10: MetersPerSecond, at: Fetch) -> f32 {
    let open = MetersPerSecond(u10.0.max(0.0) * (1.0 - at.shelter));
    let near = gust::mean_at(u10, at.height, at.shelter);
    wind_sea::capillary_variance(open, near, at.distance).sqrt()
}

/// Speed at which gust patches cross the water, as a fraction of the wind speed above it.
pub const PATCH_CARRY: f32 = 0.8;
/// Time over which a gust patch (cat's paw) appears and fades (s).
pub const PATCH_LIFE: f32 = 15.0;
/// Time for ripples to rise and to fade (s). Capillary waves rise quickly as the wind picks up and die out within
/// seconds through viscosity when it drops. A gust also takes a few seconds to cross a pond.
pub const RISE: f32 = 1.0;
pub const FADE: f32 = 4.0;
/// Averaging time (s) for the wind direction and speed acting on the water: a gust does not turn abruptly as it
/// crosses.
pub const STEADY: f32 = 4.0;
