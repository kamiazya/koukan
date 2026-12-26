//! Lenticular clouds in the lee of an isolated mountain. Strong wind crossing the mountain oscillates up
//! and down on the lee side; air cools and forms cloud at the wave crests, and the cloud evaporates in the
//! troughs. The droplets are replaced all the time, but the cloud appears to stand still at the crest
//! (Weathernews, "Cap clouds and hanging clouds appear around Mt. Fuji", title translated from Japanese,
//! 2025-02-12). Behind an isolated peak they are disc- or wing-shaped with smooth edges (WMO International
//! Cloud Atlas, lenticularis: lens or almond shapes, often elongated, with well-defined outlines). A cap
//! cloud is the same kind of wave crest above the summit, and these clouds stand at the crests downwind, so
//! both need the same strong, moist wind aloft (see `sky::clouds::peak`).
//!
//! - The distance between crests (horizontal wavelength) is 5 to 35 km, about 10 km on average (EUMETRAIN,
//!   "Physical Background Of Lee Waves"). Observations in Tasmania gave 8.2 km (sonde) and 8.9 km
//!   (satellite; Reeder et al. 1999). Here 8 to 12 km is chosen per day.
//! - Trapped waves lie in the lowest 1 to 5 km of the troposphere (same EUMETRAIN page). The cloud height
//!   is chosen per day from 2.5 to 4 km, the height of altocumulus.
//! - The wind aloft is estimated from the wind at the ground, both speed and direction. Without a wind
//!   direction there is no cloud.
//! - The number of stacked discs ("pile of plates") has no source. It was matched to photographs.

use crate::sky::clouds::{CAP_MID, CAP_SPREAD, CAP_WIND, COVERED, PeakWeather, USUAL_SPREAD};
use koukan_util::units::Bearing;

/// Lenticular clouds in the lee of a mountain.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct Lenticular {
    /// Density (0 for none, up to 1).
    pub amount: f32,
    /// Height of the centre of the lens (m above ground).
    pub height: f32,
    /// Distance between wave crests (m). The nearest cloud is one wavelength downwind of the summit.
    pub wavelength: f32,
    /// The direction the wind blows towards.
    pub toward: Bearing,
    /// Number of lenses stacked vertically (1 to 3).
    pub layers: f32,
}

/// Range of the distance between wave crests (m), and of the height of the lens centre (m above ground).
const WAVELENGTH: (f32, f32) = (8_000.0, 12_000.0);
const HEIGHT: (f32, f32) = (2_500.0, 4_000.0);
/// Chance of a cloud on a day that meets the conditions (same as for cap clouds; no source), and two
/// independent chances that each add one more layer.
const LENS_CHANCE: f32 = 0.5;
const LENS_TWO: f32 = 0.3;
const LENS_THREE: f32 = 0.1;

/// Lenticular clouds for the weather `w` and the direction `wind_from` that the ground wind blows from. The
/// random choices depend only on `seed` and the day of the year, so they stay fixed within a day.
#[must_use]
pub fn lenticular(w: PeakWeather, wind_from: Option<Bearing>, seed: u64) -> Lenticular {
    use crate::sky::math::smoothstep;
    let Some(from) = wind_from else {
        return Lenticular::default();
    };
    let fin = |v: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
    let (low, mid) = (fin(w.low.get()), fin(w.mid.get()));
    let day = u64::try_from(w.day_of_year.max(0)).unwrap_or(0);
    let roll = |what: u32| crate::sky::math::unit_of(seed.rotate_left(what) ^ day);
    let spread = w
        .air
        .zip(w.dew)
        .filter(|(a, d)| a.is_finite() && d.is_finite())
        .map(|(a, d)| (a.0, d.0))
        .map_or(USUAL_SPREAD, |(a, d)| (a - d).max(0.0));
    let windy = smoothstep(
        CAP_WIND.0,
        CAP_WIND.1,
        if w.wind.is_finite() {
            w.wind.max(koukan_util::units::MetersPerSecond::ZERO)
        } else {
            koukan_util::units::MetersPerSecond::ZERO
        },
    );
    let aloft = smoothstep(CAP_MID.0, CAP_MID.1, mid).max(smoothstep(CAP_SPREAD.1, CAP_SPREAD.0, spread));
    let amount = if w.rain || roll(0) >= LENS_CHANCE {
        0.0
    } else {
        windy * aloft * (1.0 - smoothstep(COVERED.0, COVERED.1, low))
    };
    let layers = 1.0 + f32::from(u8::from(roll(23) < LENS_TWO)) + f32::from(u8::from(roll(41) < LENS_THREE));
    Lenticular {
        amount,
        height: HEIGHT.0 + (HEIGHT.1 - HEIGHT.0) * roll(7),
        wavelength: WAVELENGTH.0 + (WAVELENGTH.1 - WAVELENGTH.0) * roll(13),
        toward: from.opposite(),
        layers,
    }
}
